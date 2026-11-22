"""Contrôle d'un rendu final : calage des coupes sur la grosse caisse et décalage des bruitages.
Usage : python check_render.py film_avec_musique.mp4 film_sans_musique.mp4 dossier_audio"""
import subprocess, sys, tempfile, os
import numpy as np, librosa
from scipy.signal import butter, sosfilt

mus, nomus, audio_dir = sys.argv[1:4]
tmp = tempfile.mkdtemp()
def wav(src, name):
    out = os.path.join(tmp, name)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", src, "-vn", "-ac", "1", "-ar", "44100", "-acodec", "pcm_s16le", out], check=True)
    return librosa.load(out, sr=44100)[0]

T, t0 = 0.4839, 0.012 + 0.0423
F = lambda b: round((t0 + b * T) * 30)
y = wav(mus, "m.wav")
sos = butter(4, [40, 160], btype="band", fs=44100, output="sos")
on = librosa.onset.onset_detect(y=sosfilt(sos, y), sr=44100, hop_length=128, units="time", backtrack=True)
cuts = {8: "plan 2", 20: "plan 3", 32: "absorption", 34: "plan 4", 43: "passage", 46: "plan 6", 58: "repose",
        60: "plan 7", 66: "gaffe", 72: "plan 8", 78: "plan 9", 80: "pose marque"}
worst = 0
for b, name in cuts.items():
    near = on[np.argmin(np.abs(on - (t0 + b * T)))]
    e = (F(b) / 30 - near) * 30
    worst = max(worst, abs(e))
    print(f"temps {b:2d} {name:12s} image {F(b):4d}  écart {e:+.2f} img")
print(f"écart maximal {worst:.2f} image (seuil 3, idéal 1,5)")

# Bruitages : corrélation sur la version sans musique (attendu ≈ 0 après compensation)
z = wav(nomus, "n.wav")
for name, f_at, lag in (("click-camera.mp3", None, 5.8), ("bass-hit-short.mp3", F(66), 2.6)):
    if f_at is None:
        continue
    s, _ = librosa.load(os.path.join(audio_dir, name), sr=44100)
    s = s[: int(0.3 * 44100)]
    exp = f_at / 30 - lag / 30
    a, b = int((exp - 0.3) * 44100), int((exp + 0.3) * 44100)
    c = np.correlate(z[a:b], s, "valid")
    got = (a + np.argmax(np.abs(c))) / 44100
    print(f"{name} : pic attendu à l'image {f_at}, mesuré {(got + lag / 30) * 30:.2f} (écart {(got - exp) * 30:+.2f} img)")
