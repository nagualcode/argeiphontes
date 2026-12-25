#!/usr/bin/env python3
"""Offline audio quality analyzer for Argeiphontes Lyre WAV renders."""
import math
import struct
import sys
import wave


def analyze(path: str) -> None:
    with wave.open(path, "rb") as w:
        ch = w.getnchannels()
        sr = w.getframerate()
        nframes = w.getnframes()
        raw = w.readframes(nframes)
    samples = struct.unpack(f"<{nframes * ch}h", raw)
    left = [samples[i] / 32768.0 for i in range(0, len(samples), ch)]
    right = [samples[i + 1] / 32768.0 for i in range(0, len(samples), ch)] if ch >= 2 else left

    peak = max(max(abs(x) for x in left), max(abs(x) for x in right), 1e-12)
    rms = math.sqrt(sum(0.5 * (l * l + r * r) for l, r in zip(left, right)) / max(1, len(left)))
    dc = sum(0.5 * (l + r) for l, r in zip(left, right)) / max(1, len(left))

    # First-difference transient/click detector (> 8 sigma)
    diffs = [abs(left[i] - left[i - 1]) for i in range(1, len(left))]
    mean_d = sum(diffs) / max(1, len(diffs))
    var_d = sum((d - mean_d) ** 2 for d in diffs) / max(1, len(diffs))
    std_d = math.sqrt(var_d)
    clicks = sum(1 for d in diffs if d > mean_d + 8.0 * max(std_d, 1e-4) and d > 0.25)

    # Tail silence check (last 10% of file)
    tail_start = int(len(left) * 0.9)
    tail_rms = math.sqrt(sum(x * x for x in left[tail_start:]) / max(1, len(left) - tail_start))

    print(
        f"{path}: dur={nframes/sr:.2f}s sr={sr} "
        f"peak={20*math.log10(peak):+.2f}dBFS "
        f"rms={20*math.log10(max(rms,1e-12)):+.2f}dBFS "
        f"dc={dc:+.5f} clicks(>8s)={clicks} "
        f"tail={20*math.log10(max(tail_rms,1e-12)):+.1f}dBFS"
    )


if __name__ == "__main__":
    for p in sys.argv[1:]:
        analyze(p)
