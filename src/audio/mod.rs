//! Sound: every effect and all the music are synthesized while the game
//! runs. There are no sound files.
//!
//! * `synth`  the building blocks: struck things that ring in their modes,
//!   things that stick and slip, bubbles, crackles, throats, shaped noise,
//!   envelopes, filters, the reverb
//! * `sfx`    the recipe of every sound effect
//! * `music`  the generative music and the sounds of each place
//!
//! A sound has a place: what happens beside you is loud and dry, what
//! happens across the clearing is quieter, duller, off to one side and more
//! in the room. Under the open sky there is little room to hear; under the
//! ground there is a lot of it.
//!
//! The game never waits for sound. It queues `Sound`s and sets a `Mood`; the
//! main loop hands them to the `Player`, which sends them over a channel to
//! the `Engine`. The engine is one endless `rodio::Source`: rodio pulls
//! samples from it on its own audio thread, the engine picks up the
//! commands between samples (`try_recv`, never blocking) and mixes music and
//! effects through one shared room. Without an audio device, or built
//! without the `sound` feature, the player is silent and the game is the
//! same.
//!
//! The same engine renders offline: the gameplay video's soundtrack and the
//! sound gallery are made by feeding it the same commands at the right
//! sample and writing what comes out to a WAV file.

pub mod band;
pub mod music;
pub mod sfx;
pub mod synth;

pub use music::Mood;
pub use sfx::{Beast, Blade, Body, Key, Matter, Sfx, Stuff, Surface};

#[cfg(feature = "sound")]
use std::sync::mpsc::channel;
use std::sync::mpsc::{Receiver, Sender};
use synth::{soft, Reverb, Voice, SR};

pub const SAMPLE_RATE: u32 = SR as u32;

/// The balance: the music sits under the effects.
const MUSIC_GAIN: f32 = 0.8;
const SFX_GAIN: f32 = 1.5;

/// A sound effect and where it is heard from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    pub sfx: Sfx,
    /// how loud (1 = beside you)
    pub gain: f32,
    /// -1 left .. 1 right
    pub pan: f32,
    /// 0 here .. 1 at the edge of hearing: duller, more in the room
    pub far: f32,
    /// seconds until it starts
    pub wait: f32,
}

impl Sound {
    /// A sound where you stand: your own steps, your pack, your lantern.
    pub fn here(sfx: Sfx) -> Sound {
        Sound {
            sfx,
            gain: 1.0,
            pan: 0.0,
            far: 0.0,
            wait: 0.0,
        }
    }

    /// The same sound, a little later.
    pub fn after(mut self, secs: f32) -> Sound {
        self.wait = secs;
        self
    }

    /// A sound `dx` tiles to the right and `dy` tiles below the listener.
    pub fn at(sfx: Sfx, dx: f32, dy: f32) -> Sound {
        let d = (dx * dx + dy * dy).sqrt();
        Sound {
            sfx,
            gain: 1.0 / (1.0 + (d / 6.0) * (d / 6.0)),
            pan: (dx / 8.0).clamp(-0.85, 0.85),
            far: ((d - 2.0) / 16.0).clamp(0.0, 1.0),
            wait: 0.0,
        }
    }

    /// The voice that plays it.
    fn voice(self, seed: u32) -> Voice {
        let mut v = sfx::voice(self.sfx, seed);
        if self.gain != 1.0 || self.pan != 0.0 || self.far > 0.0 {
            v.place(self.gain, self.pan, self.far);
        }
        if self.wait > 0.0 {
            v.after(self.wait);
        }
        v
    }
}

/// What the game tells the audio thread.
pub enum Cmd {
    Play(Box<Voice>),
    Mood(Mood),
    /// a cut, as in a film (the gameplay video): the piece comes in at once,
    /// at the given bar, and the last one is gone in a moment
    Cut(Mood, u32),
    /// a low lantern: 0 calm .. 1 almost out
    Tension(f32),
    /// music, effects (0..1)
    Volume(f32, f32),
    /// how near water and fire are (0..1 each)
    Air(f32, f32),
    /// one sound of a place on its own (the sound gallery)
    Solo(Option<usize>),
}

/// The mixer: the music, the effects playing now, one shared room.
pub struct Engine {
    music: music::Music,
    voices: Vec<Voice>,
    room: Reverb,
    vol_music: f32,
    vol_sfx: f32,
    want_music: f32,
    want_sfx: f32,
    /// how much of the room the effects are heard in
    room_g: f32,
    want_room: f32,
    rx: Option<Receiver<Cmd>>,
    n: u64,
    right: Option<f32>,
}

impl Engine {
    pub fn new(seed: u32) -> Engine {
        Engine {
            music: music::Music::new(seed),
            voices: Vec::with_capacity(32),
            room: Reverb::new(0.86, 0.35),
            vol_music: 0.0,
            vol_sfx: 1.0,
            want_music: 1.0,
            want_sfx: 1.0,
            room_g: Mood::Silent.room(),
            want_room: Mood::Silent.room(),
            rx: None,
            n: 0,
            right: None,
        }
    }

    /// An engine that takes its commands from a channel, between samples.
    #[cfg_attr(not(feature = "sound"), allow(dead_code))]
    pub fn listening(seed: u32, rx: Receiver<Cmd>) -> Engine {
        let mut e = Engine::new(seed);
        e.rx = Some(rx);
        e
    }

    pub fn command(&mut self, c: Cmd) {
        match c {
            Cmd::Play(v) => {
                // a crowd of sounds: the oldest gives way
                if self.voices.len() >= 28 {
                    self.voices.remove(0);
                }
                self.voices.push(*v);
            }
            Cmd::Mood(m) => {
                self.music.set_mood(m);
                self.want_room = m.room();
            }
            Cmd::Cut(m, bar) => {
                self.music.cut_to(m, bar);
                self.want_room = m.room();
            }
            Cmd::Tension(t) => self.music.set_tension(t),
            Cmd::Air(w, f) => self.music.set_air(w, f),
            Cmd::Solo(p) => self.music.set_solo(p),
            Cmd::Volume(m, s) => {
                self.want_music = m.clamp(0.0, 1.0);
                self.want_sfx = s.clamp(0.0, 1.0);
            }
        }
    }

    /// The next stereo sample.
    pub fn frame(&mut self) -> (f32, f32) {
        if self.n & 127 == 0 {
            if let Some(rx) = self.rx.take() {
                while let Ok(c) = rx.try_recv() {
                    self.command(c);
                }
                self.rx = Some(rx);
            }
            self.voices.retain(|v| !v.done());
        }
        self.n += 1;
        // volume changes glide, so muting never clicks
        self.vol_music += (self.want_music - self.vol_music) * 0.0005;
        self.vol_sfx += (self.want_sfx - self.vol_sfx) * 0.002;
        self.room_g += (self.want_room - self.room_g) * 0.0001;
        let (ml, mr, msend) = self.music.frame();
        let (mut sl, mut sr, mut ssend) = (0.0, 0.0, 0.0);
        for v in self.voices.iter_mut() {
            let (a, b) = v.frame();
            sl += a;
            sr += b;
            ssend += (a + b) * 0.5 * v.send;
        }
        let vm = self.vol_music * MUSIC_GAIN;
        let vs = self.vol_sfx * SFX_GAIN;
        let (wl, wr) = self.room.run(msend * vm + ssend * vs * self.room_g);
        let l = ml * vm + sl * vs + wl;
        let r = mr * vm + sr * vs + wr;
        (soft(l * 0.9), soft(r * 0.9))
    }
}

/// Interleaved stereo, as rodio wants it.
impl Iterator for Engine {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        let (l, r) = self.frame();
        self.right = Some(r);
        Some(l)
    }
}

#[cfg(feature = "sound")]
impl rodio::Source for Engine {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

/// The game's end of the sound: plays effects, sets the mood. Every call
/// returns at once.
pub struct Player {
    tx: Option<Sender<Cmd>>,
    seed: u32,
    mood: Mood,
    tension: f32,
    volume: (f32, f32),
    air: (f32, f32),
    #[cfg(feature = "sound")]
    _stream: Option<rodio::OutputStream>,
}

impl Player {
    /// Open the default audio device and start the engine on rodio's audio
    /// thread. With no device (or `on == false`) the player stays silent.
    pub fn new(on: bool) -> Player {
        #[cfg_attr(not(feature = "sound"), allow(unused_mut))]
        let mut p = Player {
            tx: None,
            seed: 0x51DE,
            mood: Mood::Silent,
            tension: 0.0,
            volume: (1.0, 1.0),
            air: (0.0, 0.0),
            #[cfg(feature = "sound")]
            _stream: None,
        };
        #[cfg(feature = "sound")]
        if on {
            if let Ok((stream, handle)) = rodio::OutputStream::try_default() {
                let (tx, rx) = channel();
                let engine = Engine::listening(0xC0FF_EE11, rx);
                // play_raw hands the source to rodio's mixer and returns:
                // nothing here ever waits for the sound card
                if handle.play_raw(engine).is_ok() {
                    p.tx = Some(tx);
                    p._stream = Some(stream);
                }
            }
        }
        #[cfg(not(feature = "sound"))]
        let _ = on;
        p
    }

    pub fn is_on(&self) -> bool {
        self.tx.is_some()
    }

    fn send(&mut self, c: Cmd) {
        if let Some(tx) = &self.tx {
            if tx.send(c).is_err() {
                self.tx = None;
            }
        }
    }

    pub fn play(&mut self, s: Sound) {
        if self.tx.is_none() {
            return;
        }
        self.seed = self.seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let v = s.voice(self.seed);
        self.send(Cmd::Play(Box::new(v)));
    }

    pub fn set_mood(&mut self, m: Mood) {
        if m != self.mood {
            self.mood = m;
            self.send(Cmd::Mood(m));
        }
    }

    pub fn set_tension(&mut self, t: f32) {
        if (t - self.tension).abs() > 0.02 {
            self.tension = t;
            self.send(Cmd::Tension(t));
        }
    }

    /// How near water and fire are (0..1 each): you hear them.
    pub fn set_air(&mut self, water: f32, fire: f32) {
        if (water - self.air.0).abs() > 0.02 || (fire - self.air.1).abs() > 0.02 {
            self.air = (water, fire);
            self.send(Cmd::Air(water, fire));
        }
    }

    pub fn set_volume(&mut self, music: f32, effects: f32) {
        if (music, effects) != self.volume {
            self.volume = (music, effects);
            self.send(Cmd::Volume(music, effects));
        }
    }
}

/// The audio device's library may write warnings to stderr, which would
/// scribble over the game. While the game runs, stderr goes nowhere; it
/// comes back before anything is printed (also on a panic).
#[cfg(all(feature = "sound", unix))]
pub mod quiet {
    use std::sync::atomic::{AtomicI32, Ordering};
    static SAVED: AtomicI32 = AtomicI32::new(-1);

    pub fn begin() {
        // SAFETY: plain file descriptor calls; on any failure nothing changes
        unsafe {
            let null = libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY);
            if null < 0 {
                return;
            }
            let saved = libc::dup(2);
            if saved >= 0 && libc::dup2(null, 2) >= 0 {
                SAVED.store(saved, Ordering::SeqCst);
            }
            libc::close(null);
        }
    }

    pub fn end() {
        let saved = SAVED.swap(-1, Ordering::SeqCst);
        if saved >= 0 {
            // SAFETY: restores the descriptor saved by begin()
            unsafe {
                libc::dup2(saved, 2);
                libc::close(saved);
            }
        }
    }
}

#[cfg(not(all(feature = "sound", unix)))]
pub mod quiet {
    pub fn begin() {}
    pub fn end() {}
}

/// Offline: a timeline of commands rendered to stereo samples.
pub struct Timeline {
    /// (time in seconds, command)
    pub events: Vec<(f64, TimedCmd)>,
}

#[derive(Clone, Copy, Debug)]
pub enum TimedCmd {
    Play(Sound),
    Mood(Mood),
    Cut(Mood, u32),
    Tension(f32),
    Air(f32, f32),
    Solo(Option<usize>),
}

impl Timeline {
    pub fn new() -> Timeline {
        Timeline { events: Vec::new() }
    }

    pub fn at(&mut self, t: f64, c: TimedCmd) {
        self.events.push((t, c));
    }

    /// Render `secs` seconds; the last `fade` seconds fade out.
    pub fn render(&self, secs: f64, fade: f64) -> Vec<f32> {
        let mut ev = self.events.clone();
        ev.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut e = Engine::new(0xC0FF_EE11);
        e.vol_music = 1.0;
        let total = (secs * SR as f64) as usize;
        let mut out = Vec::with_capacity(total * 2);
        let mut k = 0;
        let mut seed = 0x51DEu32;
        for i in 0..total {
            let t = i as f64 / SR as f64;
            while k < ev.len() && ev[k].0 <= t {
                match ev[k].1 {
                    TimedCmd::Play(s) => {
                        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                        e.command(Cmd::Play(Box::new(s.voice(seed))));
                    }
                    TimedCmd::Mood(m) => e.command(Cmd::Mood(m)),
                    TimedCmd::Cut(m, bar) => e.command(Cmd::Cut(m, bar)),
                    TimedCmd::Tension(x) => e.command(Cmd::Tension(x)),
                    TimedCmd::Air(w, f) => e.command(Cmd::Air(w, f)),
                    TimedCmd::Solo(p) => e.command(Cmd::Solo(p)),
                }
                k += 1;
            }
            let (l, r) = e.frame();
            let g = if fade > 0.0 && t > secs - fade {
                ((secs - t) / fade).clamp(0.0, 1.0) as f32
            } else {
                1.0
            };
            out.push(l * g);
            out.push(r * g);
        }
        out
    }
}

impl Default for Timeline {
    fn default() -> Self {
        Timeline::new()
    }
}

/// Interleaved stereo samples as a 16 bit WAV file.
pub fn write_wav(path: &str, samples: &[f32]) -> std::io::Result<()> {
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&2u16.to_le_bytes()); // stereo
    b.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    b.extend_from_slice(&(SAMPLE_RATE * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, b)
}

/// For tuning: every sound in every form as its own file, dry (no room),
/// three takes each, and each sound of a place on its own. These are what
/// is measured against real recordings.
pub fn sound_files(dir: &str) -> std::io::Result<usize> {
    std::fs::create_dir_all(dir)?;
    let mut n = 0;
    for (k, s) in Sfx::every().into_iter().enumerate() {
        let mut out: Vec<f32> = Vec::new();
        for take in 0..3u32 {
            let mut v = sfx::voice(s, 0x1234 + take * 7919 + k as u32 * 31);
            while !v.done() {
                let (l, r) = v.frame();
                out.push(l);
                out.push(r);
            }
            out.resize(out.len() + (SR * 0.35) as usize * 2, 0.0);
        }
        let name: String = format!("{:?}", s)
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        let name = name.trim_matches('-').replace("--", "-");
        write_wav(&format!("{}/sfx_{:03}_{}.wav", dir, k, name), &out)?;
        n += 1;
    }
    let mut places: Vec<(String, TimedCmd, f64)> = music::SOLOS
        .iter()
        .map(|(name, part, secs)| (name.to_string(), TimedCmd::Solo(Some(*part)), *secs as f64))
        .collect();
    places.push(("Water close by".into(), TimedCmd::Air(1.0, 0.0), 9.0));
    places.push(("A fire close by".into(), TimedCmd::Air(0.0, 1.0), 10.0));
    for (k, (name, cmd, secs)) in places.into_iter().enumerate() {
        let mut tl = Timeline::new();
        tl.at(0.0, TimedCmd::Mood(Mood::Silent));
        tl.at(0.0, TimedCmd::Solo(Some(usize::MAX)));
        tl.at(0.0, cmd);
        let lead = 2.0;
        let all = tl.render(lead + secs + 4.0, 0.0);
        let skip = (lead * SR as f64) as usize * 2;
        let name: String = name
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        write_wav(
            &format!("{}/place_{:02}_{}.wav", dir, k, name),
            &all[skip..],
        )?;
        n += 1;
    }
    Ok(n)
}

/// The pieces of music in the order of the story, each with the name of its
/// file.
const SOUNDTRACK: [(Mood, &str); 20] = [
    (Mood::Title, "title"),
    (Mood::Village, "village"),
    (Mood::Forest, "duskwood"),
    (Mood::Fight, "fight"),
    (Mood::Dungeon, "barrow"),
    (Mood::King, "king"),
    (Mood::Mere, "mere"),
    (Mood::Burrower, "burrower"),
    (Mood::Spire, "spire"),
    (Mood::Boss, "ysh"),
    (Mood::Morning, "morning"),
    (Mood::Heath, "heath"),
    (Mood::Fen, "fen"),
    (Mood::Night, "night"),
    (Mood::Drought, "drought"),
    (Mood::Deep, "wellspring"),
    (Mood::Nhal, "nhal"),
    (Mood::Rain, "rain"),
    (Mood::Death, "death"),
    (Mood::Ending, "dawn"),
];

/// The soundtrack: every piece of the music as a WAV file of its own, `secs`
/// seconds long, fading out at the end, and `tracks.txt` naming them. Each
/// piece starts from silence, the way the game starts it. Returns how many
/// files it wrote.
pub fn soundtrack(dir: &str, secs: f64) -> std::io::Result<usize> {
    std::fs::create_dir_all(dir)?;
    let mut list = String::new();
    for (k, (m, slug)) in SOUNDTRACK.iter().enumerate() {
        let mut tl = Timeline::new();
        tl.at(0.0, TimedCmd::Mood(*m));
        if *m == Mood::Death {
            tl.at(0.0, TimedCmd::Play(Sound::here(Sfx::Death)));
        }
        let name = format!("music_{:02}_{}.wav", k + 1, slug);
        write_wav(&format!("{}/{}", dir, name), &tl.render(secs, 4.0))?;
        list.push_str(&format!("{}|{}\n", name, m.name()));
    }
    std::fs::write(format!("{}/tracks.txt", dir), list)?;
    Ok(SOUNDTRACK.len())
}

/// What the typewriters of the gallery type.
const GALLERY_TYPED: &str =
    "Elder Maren waits by the well. The lantern is dying, as everything here is dying.";

/// Every sound effect one after another, then the sounds of places each on
/// its own, then every mood of the music: the sound gallery. Returns the
/// samples and a track list.
pub fn gallery() -> (Vec<f32>, Vec<(f64, String)>) {
    let mut tl = Timeline::new();
    let mut list = Vec::new();
    let mut t = 0.5;
    tl.at(0.0, TimedCmd::Mood(Mood::Silent));
    list.push((t, "SOUND EFFECTS".to_string()));
    for (name, s) in Sfx::all() {
        let len = sfx::voice(s, 1).len() as f64;
        list.push((t, name.to_string()));
        // a typewriter types a sentence, as in a conversation, in the hand
        // of the one who types on it
        if let Sfx::Type(m, Key::Letter) = s {
            use crate::typist;
            let (_, hand) = crate::hear::speech(crate::hear::typist_of(m));
            let mut last = f32::MIN;
            let mut prev = None;
            let mut end = 0.0;
            for (at, c, before) in typist::typed(GALLERY_TYPED, 0, hand) {
                if let Some(k) = typist::key_of(c, prev) {
                    if typist::heard(k, at - last) {
                        last = at;
                        let mut key = Sound::here(Sfx::Type(m, k));
                        key.gain = typist::accent(before);
                        tl.at(t + at as f64, TimedCmd::Play(key));
                    }
                }
                prev = Some(c);
                end = at;
            }
            t += end as f64 + len + 0.7;
            continue;
        }
        // footsteps and keys are heard as a little run
        let (reps, gap) = match s {
            Sfx::Step(_) => (6, 0.36),
            Sfx::Type(..) => (4, 0.3),
            _ => (1, 0.0),
        };
        for k in 0..reps {
            tl.at(t + k as f64 * gap, TimedCmd::Play(Sound::here(s)));
        }
        t += (reps as f64 * gap).max(len) + 0.7;
    }

    // the same sound from further and further away
    list.push((
        t,
        "A wolf growls: beside you, then further and further off".to_string(),
    ));
    for (k, d) in [0.0f32, 5.0, 10.0, 16.0].into_iter().enumerate() {
        let s = Sound::at(
            Sfx::Growl(Beast::Wolf),
            if k % 2 == 0 { d } else { -d },
            0.0,
        );
        tl.at(t, TimedCmd::Play(s));
        t += 1.6;
    }
    t += 1.0;

    list.push((t, "THE SOUNDS OF PLACES".to_string()));
    for (name, part, secs) in music::SOLOS {
        list.push((t, name.to_string()));
        tl.at(t, TimedCmd::Solo(Some(part)));
        t += secs as f64;
    }
    tl.at(t, TimedCmd::Solo(Some(usize::MAX)));
    list.push((t, "Water close by".to_string()));
    tl.at(t, TimedCmd::Air(1.0, 0.0));
    t += 9.0;
    list.push((t, "A fire close by".to_string()));
    tl.at(t, TimedCmd::Air(0.0, 1.0));
    t += 10.0;
    tl.at(t, TimedCmd::Air(0.0, 0.0));
    tl.at(t, TimedCmd::Solo(None));
    t += 2.5;

    list.push((t, "MUSIC".to_string()));
    let moods = [
        (Mood::Title, 38.0),
        (Mood::Village, 22.0),
        (Mood::Forest, 26.0),
        (Mood::Fight, 24.0),
        (Mood::Dungeon, 22.0),
        (Mood::King, 24.0),
        (Mood::Mere, 24.0),
        (Mood::Burrower, 22.0),
        (Mood::Spire, 18.0),
        (Mood::Boss, 22.0),
        (Mood::Morning, 24.0),
        (Mood::Heath, 18.0),
        (Mood::Fen, 20.0),
        (Mood::Night, 26.0),
        (Mood::Drought, 22.0),
        (Mood::Deep, 20.0),
        (Mood::Nhal, 20.0),
        (Mood::Rain, 20.0),
        (Mood::Death, 10.0),
        (Mood::Ending, 40.0),
    ];
    for (m, secs) in moods {
        list.push((t, m.name().to_string()));
        tl.at(t, TimedCmd::Mood(m));
        if m == Mood::Death {
            tl.at(t, TimedCmd::Play(Sound::here(Sfx::Death)));
        }
        t += secs;
    }

    // how the music changes with the game: the pieces cross-fade
    tl.at(t, TimedCmd::Mood(Mood::Silent));
    t += 4.0;
    list.push((t, "MUSIC CHANGES".to_string()));
    list.push((t, "Umbra Village; a fight breaks out and ends".to_string()));
    tl.at(t, TimedCmd::Mood(Mood::Village));
    tl.at(t + 14.0, TimedCmd::Mood(Mood::Fight));
    tl.at(t + 34.0, TimedCmd::Mood(Mood::Village));
    t += 52.0;
    list.push((t, "The morning; the world dries out".to_string()));
    tl.at(t, TimedCmd::Mood(Mood::Morning));
    tl.at(t + 14.0, TimedCmd::Mood(Mood::Drought));
    t += 44.0;
    tl.at(t, TimedCmd::Mood(Mood::Silent));
    let samples = tl.render(t + 4.0, 3.0);
    (samples, list)
}
