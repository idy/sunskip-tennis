"""Render the Sunskip Tennis score and cue bank with NumPy, SciPy and FFmpeg.

Run python3 scripts/compose.py to render the synthesized cues that v2 ships
(menu, racket, dash, point and result sounds). The v2 soundtrack, Foley and
voices are separate mastered files; see ASSETS.md. Pass --v1-extras to also
render the retired v1 themes (needs FFMPEG with libvorbis) and crowd cheers.
Each melody cell is a sixteenth note. A dash holds the note and a dot rests.
"""

import os
from pathlib import Path
import subprocess
import wave

import numpy as np
from scipy import signal
from scipy.ndimage import maximum_filter1d, uniform_filter1d


OUTPUT = Path(__file__).resolve().parents[1] / "assets" / "audio"
RATE = 32000
TAU = 2 * np.pi
rng = np.random.default_rng(724)


def clock(seconds):
    return np.arange(round(seconds * RATE)) / RATE


def pitch(note):
    natural = "C D EF G A B".index(note[0])
    return 12 * (int(note[-1]) + 1) + natural + note.count("#") - note.count("b")


def hz(key):
    return 440 * 2 ** ((key - 69) / 12)


def phase(frequency):
    return np.cumsum(frequency) * (TAU / RATE)


def edge(time, attack=0.002, release=0.012):
    return np.minimum(time / attack, 1) * np.minimum((time[-1] - time) / release, 1)


def filter_band(samples, low, high):
    sections = signal.butter(2, [low, high], btype="bandpass", fs=RATE, output="sos")
    return signal.sosfilt(sections, samples, axis=-1)


def air(time, low, high):
    noise = filter_band(rng.standard_normal(time.size), low, high)
    return noise / noise.std()


def pluck(key, duration):
    time = clock(duration + 0.11)
    angle = TAU * hz(key) * time
    strike = np.exp(-42 * time)
    note = np.sin(angle + 0.85 * strike * np.sin(2.01 * angle))
    note += 0.38 * np.sin(2.002 * angle + 0.2) * np.exp(-4 * time)
    note += 0.25 * np.sin(3.006 * angle) * np.exp(-9 * time)
    note += 0.20 * np.sin(4.075 * angle) * np.exp(-24 * time)
    note += 0.16 * np.sin(0.996 * angle + 0.3)
    note += 0.095 * air(time, 1200, 7200) * np.exp(-115 * time)
    return note * np.exp(-3.8 * time) * edge(time, 0.0015, 0.11) ** 2


def tine(key, duration):
    time = clock(duration + 0.14)
    angle = TAU * hz(key) * time
    bark = 1.35 * np.exp(-16 * time) + 0.16 * np.exp(-2 * time)
    note = np.sin(angle + bark * np.sin(2.001 * angle))
    note += 0.36 * np.sin(1.003 * angle + 0.6) + 0.11 * np.sin(2 * angle)
    return note * np.exp(-1.9 * time) * edge(time, 0.003, 0.14) ** 2


def chop(key, duration):
    time = clock(duration + 0.025)
    angle = TAU * hz(key) * time
    string = sum(
        np.sin(angle * partial * (1 + 0.00012 * partial**2)) * np.exp(-partial * 6 * time)
        / partial**0.65
        for partial in range(1, 10)
    )
    pick = air(time, 2000, 9000) * np.exp(-60 * time)
    return (string + 0.20 * pick) * np.exp(-10 * time) * edge(time, 0.001, 0.025)


def brass(key, duration):
    time = clock(duration + 0.067)
    vibrato = np.sin(TAU * 5.35 * time) * (1 - np.exp(-4 * time))
    bend = 1 - 0.048 * np.exp(-90 * time) + 0.005 * vibrato
    bend -= 0.04 * np.maximum(0, time - duration) / 0.067
    angle = phase(hz(key) * bend)
    bloom = edge(time, 0.016, 0.064)
    brightness = (0.58 + 0.39 * np.exp(-6 * time)) * bloom
    note = np.zeros_like(time)
    for partial in range(1, min(15, int(14500 / hz(key)) + 1)):
        pair = np.sin(partial * angle) + 0.49 * np.sin(partial * angle * 0.995 + 0.74)
        note += pair * brightness ** (0.73 * (partial - 1)) / partial**0.61
    note += 0.02 * air(time, 1350, 5800) * (1 + 2 * np.exp(-40 * time))
    return np.tanh(0.97 * note) * bloom * (0.70 + 0.30 * np.exp(-7 * time))


def bass(key, duration):
    time = clock(duration + 0.036)
    angle = phase(hz(key) * (1 + 0.042 * np.exp(-65 * time)))
    note = np.sin(angle) + 0.48 * np.sin(2 * angle + 0.26) * np.exp(-2.4 * time)
    note += (0.31 * np.sin(3 * angle) + 0.13 * np.sin(5 * angle)) * np.exp(-7 * time)
    note += 0.13 * np.sin(7 * angle + 0.4) * np.exp(-23 * time)
    note += 0.085 * air(time, 510, 2500) * np.exp(-100 * time)
    return np.tanh(1.15 * note) * (0.62 + 0.38 * np.exp(-5 * time)) * edge(time, 0.003, 0.036)


def membrane(time, base, bend, speed, decay):
    angle = phase(base + bend * np.exp(-speed * time))
    return np.sin(angle) * np.exp(-decay * time)


def kick():
    time = clock(0.34)
    body = membrane(time, 52, 145, 61, 13)
    body += 0.26 * membrane(time, 104, 240, 72, 27)
    beater = 0.21 * air(time, 1200, 5200) * np.exp(-340 * time)
    return np.tanh(1.35 * body + beater) * edge(time, 0.0004, 0.03)


def snare():
    time = clock(0.24)
    shell = membrane(time, 198, 115, 92, 24) + 0.37 * membrane(time, 347, 98, 80, 34)
    snaps = sum(np.exp(-240 * np.abs(time - offset)) for offset in (0.002, 0.011, 0.024))
    wires = air(time, 1550, 10600) * (0.48 * np.exp(-21 * time) + 0.24 * snaps)
    return np.tanh(shell + wires) * edge(time, 0.0006)


def conga(base):
    time = clock(0.22)
    tone = membrane(time, base, 82, 105, 18)
    tone += 0.59 * membrane(time, base * 1.55, 95, 78, 28)
    tone += 0.30 * membrane(time, base * 2.47, 135, 100, 47)
    tone += 0.32 * air(time, 750, 3800) * np.exp(-98 * time)
    return tone * edge(time, 0.0007)


def cymbal(decay, length, attack=0.001):
    time = clock(length)
    sizzle = air(time, 6200, 13700) + 0.30 * air(time, 3700, 8500)
    metal = sum(np.sin(TAU * tone * time) for tone in (5671, 7633, 8124, 9305, 10611))
    return (sizzle + 0.14 * metal) * np.exp(-decay * time) * edge(time, attack, length * 0.22)


def wrap_add(bus, samples, offset):
    offset %= bus.shape[-1]
    first = min(samples.shape[-1], bus.shape[-1] - offset)
    bus[..., offset : offset + first] += samples[..., :first]
    bus[..., : samples.shape[-1] - first] += samples[..., first:]


def room(send):
    time = clock(0.72)
    wet = np.zeros_like(send)
    for channel in range(2):
        response = air(time, 300, 7300) * np.exp(-9 * time) * edge(time, 0.037, 0.08)
        response /= np.linalg.norm(response)
        for milliseconds, level in ((14, 0.41), (31, 0.34), (52, 0.26), (77, 0.18)):
            response[round((milliseconds + channel * 4) * RATE / 1000)] += level
        spread = signal.fftconvolve(send[channel], response)
        wet[channel] = spread[: send.shape[-1]]
        wet[channel, : len(response) - 1] += spread[send.shape[-1] :]
    return wet


def master(mix):
    warmup = RATE // 4
    mix = filter_band(np.pad(mix, ((0, 0), (warmup, 0)), mode="wrap"), 31, 14400)[:, warmup:]
    mix += 0.52 * (mix - mix.mean(axis=0))
    mix = np.tanh(mix * (0.181 / np.sqrt(np.mean(mix**2))))
    peaks = maximum_filter1d(np.max(np.abs(mix), axis=0), RATE // 45, mode="wrap")
    limiter = uniform_filter1d(np.minimum(1, 0.82 / np.maximum(peaks, 0.01)), RATE // 64, mode="wrap")
    return mix * limiter


def write_ogg(name, title, mix):
    command = [
        os.environ.get("FFMPEG", "ffmpeg"), "-hide_banner", "-loglevel", "error", "-y",
        "-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", "pipe:0",
        "-c:a", "libvorbis", "-q:a", "2.5", "-fflags", "+bitexact",
        "-metadata", f"title={title}", "-metadata", "album=Sunskip Tennis",
        str(OUTPUT / f"{name}.ogg"),
    ]
    subprocess.run(command, input=mix.T.astype("<f4").tobytes(), check=True)


CHORDS = {
    "F6": "F2 A3 C4 D4 G4",
    "F": "F2 A3 C4 E4 G4",
    "Am": "A1 G3 C4 E4 B4",
    "Dm": "D2 F3 A3 C4 E4",
    "D7": "D2 F#3 A3 C4 Eb4",
    "Gm": "G2 Bb3 D4 F4 A4",
    "G13": "G2 B3 D4 F4 E5",
    "C13": "C2 Bb3 D4 E4 A4",
    "Bb": "Bb1 A3 C4 D4 F4",
    "Bbm": "Bb1 G3 C4 Db4 F4",
    "A7": "A1 G3 Bb3 C#4 E4",
    "Em7b5": "E2 G3 Bb3 D4 F4",
}

TIDEPOOL = [
    ("F6", "C5 - . A4  G4 . A4 -  - . D5 .  C5 - - ."),
    ("Am", ". . E5 .  C5 - A4 .  . . G4 .  A4 - - ."),
    ("Dm", "C5 - . A4  G4 . A4 -  - . D5 .  F5 - E5 ."),
    ("D7", "D5 - - .  . . C5 .  A4 - - .  . . . ."),
    ("Gm", ". . Bb4 D5  F5 - . D5  . . A5 -  G5 - . F5"),
    ("C13", "E5 - - .  D5 . C5 -  . . A4 .  G4 - . ."),
    ("F6", "A4 - C5 .  D5 . C5 -  - - . .  . . A4 ."),
    ("C13", "G4 - . .  . . E4 .  G4 . Bb4 -  . . . ."),
]

BOARDWALK = [
    ("Bb", "F4 - Bb4 .  D5 - - .  . . F5 .  C5 - D5 ."),
    ("Bbm", "Db5 - - -  . . C5 .  Bb4 - G4 .  . . . ."),
    ("Am", "E4 - A4 .  C5 - - .  . . E5 .  B4 - C5 ."),
    ("Dm", "D5 - - -  A4 . . C5  . . F5 -  E5 - . ."),
    ("G13", ". . D5 .  B4 . G4 -  . . A4 B4  D5 - . ."),
    ("G13", "E5 - - D5  . . B4 .  G4 - - .  . . . ."),
    ("Gm", "F4 . G4 .  A4 . Bb4 -  . . D5 .  F5 - - ."),
    ("C13", "E5 - D5 .  C5 - - .  . . G4 .  . . . ."),
]

BREAK_POINT = [
    ("Dm", "D5 . . A4  C5 - D5 .  . . F5 .  E5 D5 . ."),
    ("Dm", ". . A4 .  F4 . A4 -  . . C5 .  D5 - - ."),
    ("G13", "D5 . . B4  D5 - E5 .  . . G5 .  E5 D5 . ."),
    ("G13", ". . B4 .  G4 . A4 -  - . . .  . . . ."),
    ("Gm", "G4 . Bb4 .  D5 - . F5  . . D5 .  C5 Bb4 . ."),
    ("Bb", ". . A4 .  Bb4 . D5 -  . . F5 .  A5 - G5 ."),
    ("A7", "E5 - . C#5  A4 . E4 -  . . G4 A4  C#5 - . ."),
    ("A7", "E5 - - .  . . Bb4 .  A4 - . .  . . . ."),
]

HIGH_TIDE = [
    ("Bb", "D5 - - -  . . C5 .  Bb4 . A4 .  F4 - . ."),
    ("C13", ". . G4 .  C5 . D5 -  E5 - - .  . . . ."),
    ("Am", "C5 - - -  . . B4 .  A4 . G4 .  E4 - . ."),
    ("Dm", ". . F4 .  A4 . C5 -  D5 - . E5  . . F5 ."),
    ("Bb", "A5 - - F5  . . D5 .  F5 . C5 -  . . D5 ."),
    ("G13", "G5 - - E5  . . B4 .  D5 . A4 -  . . B4 ."),
    ("Gm", "Bb4 . A4 .  G4 - . .  F4 . G4 .  Bb4 - . ."),
    ("A7", "C#5 - - .  E5 - - .  A4 - - .  . . . ."),
]

BACKSPIN = [
    ("Gm", "G4 . . .  Bb4 . . D5  . . A4 .  . . . ."),
    ("C13", ". . G4 .  E4 - . .  . . Bb4 .  C5 . D5 ."),
    ("F", "E5 - - -  . . C5 .  A4 - - .  . . . ."),
    ("Bb", ". . F4 .  A4 . C5 .  . . D5 -  - . . ."),
    ("Em7b5", "Bb4 . . G4  . . D5 -  . . Bb4 .  A4 G4 . ."),
    ("A7", "A4 . . E4  . . G4 -  . . Bb4 .  C#5 E5 . ."),
    ("Dm", "F5 - E5 .  D5 - C5 .  A4 - . F4  . . D4 ."),
    ("A7", "E4 . G4 .  A4 . C#5 .  E5 - . .  . . . ."),
]


class Band:
    def __init__(self, score, tempo, match):
        self.step = 15 / tempo
        self.score = score
        self.match = match
        self.mix = np.zeros((2, round(RATE * len(score) * 16 * self.step)))
        self.send = np.zeros_like(self.mix)
        self.swing = 0.055 if match else 0.10
        self.dynamics = 1.0

    def play(self, tick, samples, level, pan=0, wet=0.0, delay=0.0):
        start = tick + self.swing * (tick % 2)
        offset = round((0.026 + start * self.step + delay + rng.uniform(-0.002, 0.002)) * RATE)
        gain = level * self.dynamics * rng.uniform(0.94, 1.04)
        stereo = samples * gain * np.sqrt([[1 - pan], [1 + pan]])
        wrap_add(self.mix, stereo, offset)
        if wet:
            wrap_add(self.send, stereo * wet, offset)

    def rhythm(self, bar, sparse, finale):
        start = bar * 16
        fill = bar % 8 == 7
        downbeats = (0, 6, 8, 11) if self.match else (0, 6, 10)
        if sparse:
            downbeats = (0,) if bar % 2 == 0 else (0, 7)
        elif self.match and 8 <= bar < 16:
            downbeats = (0, 4, 8, 12)
        elif bar % 2:
            downbeats = (0, 3, 8, 10, 14) if self.match else (0, 3, 8, 14)
        for beat in downbeats:
            if not fill or beat < 10:
                self.play(start + beat, kick(), 0.61 if beat % 4 == 0 else 0.50)
        for beat in (4, 12):
            if sparse:
                self.play(start + beat, conga(578), 0.23, -0.25, 0.21, 0.009)
            elif not fill or beat == 4:
                self.play(start + beat, snare(), 0.46, -0.08, 0.19, 0.008)
        if bar % 2 == 0 and not sparse:
            self.play(start + 15, snare(), 0.105, -0.14, 0.10)
        for beat in range(0, 16, 2):
            if fill and beat >= 10:
                break
            if beat in (6, 14) and not sparse:
                self.play(start + beat, cymbal(15, 0.24), 0.064, 0.33, 0.08)
            elif not sparse or beat % 4 == 2:
                self.play(start + beat, cymbal(47, 0.09), 0.067 if beat % 4 else 0.039, 0.33)
        if bar % 8 >= 2 or finale:
            for beat in range(16):
                shake = cymbal(37, 0.085, 0.012)
                self.play(start + beat, shake, (0.018, 0.028, 0.048, 0.023)[beat % 4], -0.61)
        clave = (2, 5, 9, 11, 14, 15) if bar % 2 else (3, 6, 7, 10, 13)
        for beat in clave:
            if not fill or beat < 10:
                high = beat in (2, 3, 7, 11, 15)
                self.play(start + beat, conga(389 if high else 266), 0.102 if high else 0.148,
                          -0.47 if high else -0.28, 0.15)
        if bar % 8 == 0:
            self.play(start, cymbal(4.1, 1.1), 0.103 if not sparse else 0.048, -0.31, 0.18)
        if fill:
            self.play(start + 10, cymbal(5.8, self.step * 5.55, 0.014)[::-1], 0.101, 0.39, 0.16)
            self.play(start + 10, snare(), 0.38, 0.10, 0.21)
            for beat, tone in ((12, 327), (13, 278), (14, 183), (15, 137)):
                if beat != 13 or bar % 16 == 15:
                    self.play(start + beat, conga(tone), 0.29, (beat - 13) * 0.23, 0.22)

    def groove(self, bar, chord, sparse):
        start = bar * 16
        root, *keys = map(pitch, CHORDS[chord].split())
        next_chord = self.score[(bar + 1) % len(self.score)][0]
        destination = pitch(CHORDS[next_chord].split()[0])
        approach = destination + (1 if root > destination else -1)
        third = root + (3 if "m" in chord else 4)
        fifth = root + (6 if chord == "Em7b5" else 7)
        if bar % 8 == 7:
            walk = [(0, root, 3), (4, fifth, 1), (6, root + 12, 2), (10, root, 1)]
        elif bar % 4 == 2 or sparse:
            walk = [(0, root, 3.7), (4, third, 3.6), (8, fifth, 3.7), (12, approach, 3.5)]
        elif bar % 2:
            walk = [(0, root, 2.5), (3, third, 1), (6, fifth, 1.8), (8, root + 12, 2.6),
                    (11, fifth, 1.5), (14, approach, 1.75)]
        else:
            walk = [(0, root, 2.8), (4, fifth, 1.2), (6, root + 12, 2.7), (10, fifth, 1.8),
                    (12, third, 1), (14, approach, 1.85)]
        for beat, key, length in walk:
            self.play(start + beat, bass(key, self.step * length), 0.412 if beat == 0 else 0.36)
        comp = ((0, 5.3), (10, 2.8)) if sparse else ((0, 2.3), (6, 1.2), (11, 2.1))
        if bar % 2 and not sparse:
            comp = ((0, 1.4), (3, 2.5), (8, 1.6), (14, 1))
        for beat, length in comp:
            if bar % 8 == 7 and beat > 10:
                continue
            for index, key in enumerate(keys):
                self.play(start + beat, tine(key, length * self.step), 0.115, -0.43 + index * 0.11,
                          0.14, 0.005 * index)
        if not sparse:
            for beat in ((2, 7, 10) if bar % 2 else (2, 6, 10, 14)):
                for index, key in enumerate(keys[1:]):
                    self.play(start + beat, chop(key + 12, 0.07), 0.105, 0.52, 0.10, 0.004 * index)

    def melody(self, bar, chord, line, sparse, finale):
        notes = line.split()
        assert len(notes) == 16, line
        start = bar * 16
        horns = 8 <= bar < 16 and bar % 4 < 2
        for beat, note in enumerate(notes):
            if note in (".", "-"):
                continue
            length = 1
            while beat + length < len(notes) and notes[beat + length] == "-":
                length += 1
            key = pitch(note)
            duration = self.step * (length - 0.20)
            level = 0.40 if beat % 4 == 0 or length > 1 else 0.32
            if horns:
                self.play(start + beat, brass(key, duration), level * 0.97, 0.09, 0.24)
                self.play(start + beat, brass(key - 12, duration), level * 0.50, -0.24, 0.18, 0.011)
            else:
                lead = tine if sparse else pluck
                samples = lead(key, duration)
                self.play(start + beat, samples, level, -0.09, 0.22)
                self.play(start + beat + 3, samples, level * 0.14, 0.52, 0.30)
                if finale and (length > 1 or beat % 4 == 0):
                    self.play(start + beat, brass(key - 12, duration), 0.19, 0.22, 0.19, 0.009)
        if sparse or horns:
            return
        accents = {1: (0, 8), 3: (11, 14), 5: (0, 8), 6: (10, 12), 7: (0, 6, 10)}
        chord_keys = list(map(pitch, CHORDS[chord].split()[1:]))
        for beat in accents.get(bar % 8, ()):
            for index, key in enumerate(chord_keys[::2] + [chord_keys[0] + 12]):
                self.play(start + beat, brass(key, self.step * 0.95), 0.145, 0.42 - 0.33 * index,
                          0.24, 0.005 * index)

    def render(self):
        for bar, (chord, line) in enumerate(self.score):
            sparse = 16 <= bar < 20 if self.match else 8 <= bar < 10
            finale = bar >= len(self.score) - 8
            self.dynamics = 0.83 if sparse else 1.06 if finale else 1.0
            self.rhythm(bar, sparse, finale)
            self.groove(bar, chord, sparse)
            self.melody(bar, chord, line, sparse, finale)
        return master(self.mix + room(self.send))


def music():
    title = TIDEPOOL + BOARDWALK + TIDEPOOL[:6] + [
        ("F6", "A4 - C5 .  D5 . F5 -  - . E5 .  C5 - . A4"),
        ("C13", "Bb4 - A4 .  G4 . E4 .  G4 - - .  . . . ."),
    ]
    match = BREAK_POINT + HIGH_TIDE + BACKSPIN + BREAK_POINT[:6] + [
        ("A7", "E5 . . C#5  E5 . G5 -  . . E5 C#5  A4 - . ."),
        ("A7", "Bb4 - A4 .  G4 . E4 .  C#5 - - .  . . . ."),
    ]
    write_ogg("title", "Tidepool Hop", Band(title, 116, False).render())
    write_ogg("match", "Break Point Bay", Band(match, 134, True).render())


def layer(track, at, samples, gain=1):
    start = round(at * RATE)
    end = min(start + len(samples), len(track))
    track[start:end] += gain * samples[: end - start]


def court(samples, amount):
    tail = np.pad(samples, (0, round(0.085 * RATE)))
    reflection = filter_band(samples, 440, 6300)
    for delay, volume in ((0.017, 0.53), (0.029, -0.34), (0.048, 0.26), (0.081, -0.12)):
        layer(tail, delay, reflection, amount * volume)
    return tail


def write_cue(name, samples, peak):
    samples = filter_band(samples, 53, 11300)
    samples = np.tanh(samples * 1.30 / np.max(np.abs(samples)))
    samples = signal.sosfilt(signal.butter(2, 38, btype="highpass", fs=RATE, output="sos"), samples)
    samples = signal.resample_poly(samples, 3, 4)
    samples *= np.clip(np.arange(len(samples))[::-1] / 192, 0, 1)
    samples *= peak / np.max(np.abs(samples))
    with wave.open(str(OUTPUT / f"{name}.wav"), "wb") as output:
        output.setparams((1, 2, 24000, len(samples), "NONE", "NONE"))
        output.writeframes(np.round(32767 * samples).astype("<i2").tobytes())


def whip(time, center, width):
    wind = np.zeros_like(time)
    for shift, low, high in ((-0.35, 390, 1250), (0.15, 1250, 3900), (0.76, 3400, 8800)):
        distance = (time - center) / width - shift
        wind += air(time, low, high) * np.exp(-2.2 * distance**2)
    return wind * edge(time, 0.001)


def thwack(tuning, cut):
    time = clock(0.155)
    pop = membrane(time, 152 * tuning, 167, 112, 49)
    pop += 0.61 * membrane(time, 316 * tuning, 105, 132, 70)
    strings = np.zeros_like(time)
    for tone, level, decay in ((504, 0.77, 43), (721, 0.49, 61), (1024, 0.35, 79), (1592, 0.25, 97)):
        strings += level * membrane(time, tone * tuning, 72, 240, decay)
    felt = air(time, 1800, 10300) * np.exp(-310 * time)
    felt += 0.5 * air(time, 810, 3600) * np.exp(-97 * time)
    attack = np.tanh(1.24 * pop + strings + 0.84 * felt) * edge(time, 0.00027)
    return attack + cut * whip(time, 0.011, 0.025)


def curl(time, pitches, decay):
    contour = np.interp(time, np.linspace(0, time[-1], len(pitches)), pitches)
    angle = phase(contour)
    return (np.sin(angle) + 0.18 * np.sin(2 * angle)) * np.exp(-decay * time) * edge(time, 0.009, 0.044)


def actions():
    write_cue("hit", court(thwack(1, 0.18), 0.38), 0.85)

    perfect = np.zeros_like(clock(0.31))
    layer(perfect, 0, thwack(1.09, 0.15))
    for index, key in enumerate((81, 88, 93)):
        layer(perfect, 0.008 + index * 0.033, pluck(key, 0.084), 0.43 - index * 0.06)
    write_cue("perfect", court(perfect, 0.39), 0.86)

    time = clock(0.47)
    smash = 0.86 * membrane(time, 76, 232, 50, 15) * edge(time, 0.0006)
    smash += 0.23 * whip(time, 0.054, 0.10)
    smash += 0.28 * curl(time, (1610, 510, 360, 240), 8)
    layer(smash, 0, thwack(0.92, 0.19), 1.34)
    layer(smash, 0.013, thwack(1.36, 0.12), 0.49)
    for index, key in enumerate((74, 81, 86, 88, 93)):
        layer(smash, 0.035 + index * 0.032, pluck(key, 0.16), 0.53 - index * 0.04)
    write_cue("super", court(smash, 0.55), 0.94)

    time = clock(0.19)
    slice_hit = whip(time, 0.062, 0.065) * 0.19
    slice_hit += 0.24 * curl(time, (2910, 2130, 1140, 750), 13)
    layer(slice_hit, 0, thwack(1.23, 0.22))
    write_cue("slice", court(slice_hit, 0.25), 0.82)

    time = clock(0.295)
    lob = 0.37 * curl(time, (410, 682, 954, 1114, 988), 5)
    layer(lob, 0, thwack(0.88, 0.13))
    write_cue("lob", court(lob, 0.32), 0.83)

    time = clock(0.135)
    bounce = membrane(time, 184, 153, 116, 40)
    bounce += 0.59 * membrane(time, 582, 189, 170, 61)
    bounce += 0.29 * membrane(time, 981, 97, 190, 91)
    bounce += 0.53 * air(time, 1550, 6600) * np.exp(-331 * time)
    write_cue("bounce", court(bounce * edge(time, 0.00032), 0.32), 0.62)

    time = clock(0.20)
    dash = 0.42 * whip(time, 0.042, 0.081)
    dash += 0.36 * curl(time, (810, 1410, 890, 510), 19)
    dash += 0.75 * membrane(time, 112, 116, 68, 38) * edge(time, 0.001)
    write_cue("dash", dash, 0.58)

    time = clock(0.29)
    miss = curl(time, (550, 429, 229, 157), 6) + 0.32 * whip(time, 0.029, 0.071)
    write_cue("miss", court(miss, 0.24), 0.58)


def menus():
    for name, notes, gap, level in (
        ("move", (79,), 0.0, 0.39),
        ("accept", (72, 77, 81), 0.058, 0.53),
        ("back", (74, 69), 0.065, 0.46),
    ):
        cue = np.zeros_like(clock(0.128 if name == "move" else 0.32))
        for index, key in enumerate(notes):
            layer(cue, index * gap, pluck(key, 0.068), 0.69)
            layer(cue, index * gap, conga(hz(key - 12)), 0.45)
        write_cue(name, cue, level)


VOWELS = {
    "ee": (305, 2270, 2980),
    "ah": (810, 1280, 2640),
    "oh": (485, 940, 2470),
    "eh": (552, 1880, 2580),
    "oo": (335, 780, 2240),
}


def syllable(length, pitches, vowels, size, drive):
    time = clock(length)
    frequency = np.interp(time, np.linspace(0, length, len(pitches)), pitches)
    vibrato = 0.011 * np.sin(TAU * 5.8 * time) * np.clip((time - 0.1) * 12, 0, 1)
    frequency *= 1 + vibrato + 0.004 * air(time, 21, 98)
    angle = phase(frequency)
    transition = np.clip((time / length - 0.10) * 2.1, 0, 1)
    start = np.array(VOWELS[vowels[0]])[:, None]
    end = np.array(VOWELS[vowels[1]])[:, None]
    formants = (start + transition * (end - start)) * size
    voice = 0.32 * np.sin(angle)
    for harmonic in range(1, int(6100 / max(pitches))):
        tone = frequency * harmonic
        envelope = 0.11 / harmonic
        for formant, width, strength in zip(formants, (124, 167, 265), (1, 0.71, 0.35)):
            envelope += strength * np.exp(-0.5 * ((tone - formant) / (width * size)) ** 2)
        voice += np.sin(angle * harmonic + 0.21 * harmonic**2) * envelope / harmonic**0.48
    voice *= 1 + 0.038 * air(time, 12, 58)
    breath = air(time, 970, 5100) * (0.024 + 0.085 * np.exp(-75 * time))
    return (np.tanh(drive * voice) + breath) * edge(time, 0.013, length * 0.29)


def cheers():
    calls = {
        "coral": (1.15, 1.16, [
            (0, 0.132, (244, 293, 298, 271), ("ee", "ah"), 74),
            (0.17, 0.226, (320, 392, 394, 378, 329), ("ah", "ah"), 79),
        ]),
        "gold": (1.21, 0.88, [
            (0.024, 0.15, (290, 347, 353, 372), ("ee", "eh"), 77),
            (0.166, 0.25, (395, 443, 448, 440, 414, 386), ("eh", "ee"), 81),
        ]),
        "violet": (0.96, 1.47, [
            (0, 0.16, (102, 131, 133, 128), ("oo", "oh"), 60),
            (0.165, 0.245, (151, 197, 192, 173, 135), ("oh", "ah"), 67),
        ]),
        "blue": (1.03, 0.94, [
            (0, 0.19, (161, 192, 196, 188), ("ee", "oh"), 67),
            (0.236, 0.137, (180, 167, 165, 151), ("ee", "ee"), 64),
        ]),
    }
    for name, (size, drive, notes) in calls.items():
        voice = np.zeros_like(clock(notes[-1][0] + notes[-1][1] + 0.043))
        for when, duration, pitches, vowels, key in notes:
            layer(voice, when, syllable(duration, pitches, vowels, size, drive))
            layer(voice, when + 0.018, tine(key, duration * 0.54), 0.125)
        if name == "coral":
            layer(voice, 0.154, whip(clock(0.034), 0.004, 0.011), 0.115)
        elif name == "gold":
            layer(voice, 0, whip(clock(0.065), 0.02, 0.032), 0.061)
        elif name == "blue":
            hiss = clock(0.092)
            layer(voice, 0.164, air(hiss, 3200, 7300) * edge(hiss, 0.028, 0.042), 0.093)
        write_cue(f"voice_{name}", court(voice, 0.28), 0.43)


def audience(length):
    time = clock(length)
    crowd = air(time, 470, 2550) * 0.46 + air(time, 2500, 8100) * 0.26
    for _ in range(51):
        start = rng.uniform(0, length * 0.38)
        chant = clock(rng.uniform(0.28, 0.78) * length)
        base = rng.uniform(188, 554)
        contour = np.interp(chant / chant[-1], [0, 0.33, 1], [0.8, 1.19, rng.uniform(0.74, 1.36)])
        angle = phase(base * contour * (1 + 0.019 * np.sin(45 * chant)))
        shout = np.sin(angle) + 0.68 * np.sin(2 * angle) + 0.23 * np.sin(3 * angle)
        layer(crowd, start, shout * edge(chant, 0.057, 0.10), 0.29)
    for _ in range(round(98 * length)):
        clap = clock(0.039)
        slap = air(clap, rng.uniform(660, 1400), 5800)
        layer(crowd, rng.uniform(0, length), slap * np.exp(-123 * clap) * edge(clap, 0.0005), 1.73)
    crowd *= edge(time, 0.083, length * 0.44)
    return crowd / np.max(np.abs(crowd))


def stings():
    point = audience(0.72)
    layer(point, 0.002, pluck(79, 0.082), 0.65)
    layer(point, 0.083, pluck(84, 0.128), 0.56)
    write_cue("point", point, 0.70)
    win = np.zeros_like(clock(1.73))
    layer(win, 0.22, audience(1.47), 0.85)
    for beat, notes in (
        (0, "F3 A4 C5"), (0.16, "C4 E4 G4"), (0.245, "F3 C4 A4"),
        (0.42, "G3 Bb4 D5"), (0.60, "E3 G4 C5"), (0.83, "F3 A4 C5 F5"),
    ):
        final = beat == 0.83
        for key in map(pitch, notes.split()):
            layer(win, beat, brass(key, 0.46 if final else 0.084), 0.49)
        layer(win, beat, kick(), 0.55)
    layer(win, 0.83, cymbal(6, 0.77), 0.26)
    for index, key in enumerate((77, 81, 84, 86, 89)):
        layer(win, 0.87 + index * 0.078, pluck(key, 0.237), 0.67)
    write_cue("win", court(win, 0.44), 0.77)

    lose = np.zeros_like(clock(1.46))
    for beat, key in ((0, 72), (0.21, 69), (0.38, 67), (0.59, 65), (0.91, 62)):
        layer(lose, beat, brass(key - 12, 0.29 if key == 62 else 0.12), 0.77)
        layer(lose, beat, tine(key, 0.34), 0.53)
    for key in (38, 53, 57, 60, 64):
        layer(lose, 0.91, tine(key, 0.38), 0.23)
    layer(lose, 0.91, cymbal(8, 0.43), 0.082)
    write_cue("lose", court(lose, 0.45), 0.61)


if __name__ == "__main__":
    import sys

    OUTPUT.mkdir(exist_ok=True, parents=True)
    actions()
    menus()
    stings()
    if "--v1-extras" in sys.argv:
        music()
        cheers()
