"""Analyse rythmique d'une musique (méthode music-beat-sync de video-shotcraft).
Sortie : beat_data.json (bpm, t0, T, beats, hits, rms, sections) et grid_drift.json.
Toutes les durées restent en secondes flottantes ; la conversion en images se fait dans Remotion.
Usage : python analyze.py musique.mp3 [durée_analysée_s]"""
import json, sys
from pathlib import Path
import numpy as np
import librosa
from scipy.signal import butter, sosfilt

src = Path(sys.argv[1])
dur = float(sys.argv[2]) if len(sys.argv) > 2 else 90.0
y, sr = librosa.load(src, sr=44100, mono=True, duration=dur)
perc = librosa.effects.percussive(y, margin=2.0)

# 1. Grille : beat_track sur la part percussive, puis ajustement linéaire t_i = t0 + i*T
_, beats = librosa.beat.beat_track(y=perc, sr=sr, tightness=400, units="time")
i = np.arange(len(beats))
T, t0 = np.linalg.lstsq(np.vstack([i, np.ones_like(i)]).T, beats, rcond=None)[0]
# ramener t0 au premier temps >= 0
t0 = t0 - np.floor(t0 / T) * T
res = beats - (t0 + np.round((beats - t0) / T) * T)

def band_env(lo, hi):
    sos = butter(4, [lo, hi], btype="band", fs=sr, output="sos")
    env = librosa.onset.onset_strength(y=sosfilt(sos, perc), sr=sr, hop_length=256)
    return env / (env.max() or 1), librosa.times_like(env, sr=sr, hop_length=256)

kick, kt = band_env(40, 160)

# Correction de phase : beat_track peut se caler sur les contretemps (charleston ouverte en
# house). La bonne phase est celle où la grosse caisse tombe sur les temps entiers.
def kick_at(phase):
    g = phase + np.arange(int((dur - 1 - phase) / T)) * T
    return np.mean([kick[np.argmin(np.abs(kt - x))] for x in g])
alt = t0 + T / 2 if t0 + T / 2 < T else t0 - T / 2
phase_note = f"phase beat_track {t0:.4f}s (kick {kick_at(t0):.3f}) / décalée {alt:.4f}s (kick {kick_at(alt):.3f})"
if kick_at(alt) > kick_at(t0):
    t0 = alt
    phase_note += " -> phase décalée retenue"
print(phase_note)
snare_body, _ = band_env(150, 500)
snare_top, _ = band_env(1000, 3000)
snare = np.sqrt(snare_body * snare_top)
hat, _ = band_env(6000, 14000)
onsets = librosa.onset.onset_detect(y=perc, sr=sr, hop_length=256, units="time", backtrack=False)

# 2. Validation des grilles candidates 0,5x / 1x / 2x contre les attaques réelles
def score(period, phase):
    n = int((dur - phase) / period)
    grid = phase + np.arange(n) * period
    d = np.array([np.min(np.abs(onsets - g)) for g in grid])
    hit = d < 0.035
    slope = np.polyfit(grid[hit], (grid[hit] - np.array([onsets[np.argmin(np.abs(onsets - g))] for g in grid[hit]])), 1)[0] if hit.sum() > 3 else 0
    k_on = np.mean([kick[np.argmin(np.abs(kt - g))] for g in grid])
    return dict(period=period, bpm=60 / period, match=float(hit.mean()), mean_abs_ms=float(d[hit].mean() * 1000),
                drift_ms_total=float(abs(slope) * (grid[-1] - grid[0]) * 1000), kick_on_grid=float(k_on))

cands = {"0.5x": score(2 * T, t0), "1x": score(T, t0), "2x": score(T / 2, t0)}

# 3. Chocs par temps (temps entiers et demi-temps) et énergie RMS par mesure
hits = []
n_beats = int((dur - t0) / T)
for n2 in range(2 * n_beats):
    t = t0 + n2 * T / 2
    j = np.argmin(np.abs(kt - t))
    w = slice(max(0, j - 3), j + 4)
    for k, env in (("kick", kick), ("snare", snare), ("hihat", hat)):
        s = float(env[w].max())
        if s > 0.25:
            hits.append({"beat": n2 / 2, "t": float(kt[w][np.argmax(env[w])]), "s": round(s, 3), "k": k})

rms = librosa.feature.rms(y=y, hop_length=512)[0]
rt = librosa.times_like(rms, sr=sr, hop_length=512)
bars = []
for b in range(int((dur - t0) / (4 * T))):
    m = (rt >= t0 + b * 4 * T) & (rt < t0 + (b + 1) * 4 * T)
    bars.append(float(rms[m].mean()))
bars_n = (np.array(bars) / max(bars)).round(3).tolist()

out = dict(source=src.name, bpm=60 / T, t0=t0, T=T, residual_max_ms=float(np.abs(res).max() * 1000),
           residual_p90_ms=float(np.percentile(np.abs(res), 90) * 1000),
           beats=[t0 + n * T for n in range(n_beats)], hits=hits, rms_per_bar=bars_n)
Path("beat_data.json").write_text(json.dumps(out, indent=1))
Path("grid_drift.json").write_text(json.dumps(cands, indent=1))

print(f"BPM={60/T:.3f} t0={t0:.4f}s T={T:.5f}s résidu max {np.abs(res).max()*1000:.0f}ms p90 {np.percentile(np.abs(res),90)*1000:.0f}ms")
for k, v in cands.items():
    print(f"  grille {k}: bpm {v['bpm']:.2f} match {v['match']:.3f} écart moyen {v['mean_abs_ms']:.1f}ms "
          f"dérive {v['drift_ms_total']:.1f}ms kick moyen sur la grille {v['kick_on_grid']:.3f}")
print("énergie par mesure :", " ".join(f"{b}:{v:.2f}" for b, v in enumerate(bars_n[:28])))
for k in ("kick", "snare", "hihat"):
    on = [h for h in hits if h["k"] == k]
    whole = sum(1 for h in on if h["beat"] % 1 == 0)
    print(f"  {k}: {len(on)} chocs, {whole} sur temps entiers")
top = sorted([h for h in hits if h["k"] == "kick" and h["beat"] < 100], key=lambda h: -h["s"])[:8]
print("kicks les plus forts (temps < 100) :", [(h["beat"], h["s"]) for h in top])
