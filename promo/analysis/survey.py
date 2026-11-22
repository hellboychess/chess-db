"""Survol des 5 musiques de la bibliothèque : tempo (ajustement d'une grille régulière),
résidu, et énergie RMS par mesure de 4 temps pour repérer intro / montée / pleine énergie."""
import sys
from pathlib import Path
import numpy as np
import librosa

BGM = Path(sys.argv[1])
for f in sorted(BGM.glob("*.mp3")):
    y, sr = librosa.load(f, sr=22050, mono=True)
    _, beats = librosa.beat.beat_track(y=y, sr=sr, tightness=400, units="time")
    i = np.arange(len(beats))
    T, t0 = np.linalg.lstsq(np.vstack([i, np.ones_like(i)]).T, beats, rcond=None)[0]
    res = beats - (t0 + i * T)
    rms = librosa.feature.rms(y=y)[0]
    rt = librosa.times_like(rms, sr=sr)
    bar = 4 * T
    n_bars = int((rt[-1] - t0) / bar)
    prof = []
    for b in range(min(n_bars, 40)):
        m = (rt >= t0 + b * bar) & (rt < t0 + (b + 1) * bar)
        prof.append(rms[m].mean())
    prof = np.array(prof) / max(prof)
    line = "".join(" ▁▂▃▄▅▆▇█"[min(8, int(v * 8.99))] for v in prof)
    print(f"{f.name:24s} BPM={60/T:7.2f} t0={t0:.3f}s résidu max={np.abs(res).max()*1000:5.0f}ms "
          f"(p90 {np.percentile(np.abs(res),90)*1000:4.0f}ms)  mesures 0-39: {line}")
