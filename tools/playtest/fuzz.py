"""Random play input for playtests: `python fuzz.py SEED SECONDS [START]` prints an
input script (docs/player.md) mixing moves, ninja runs, attack strings, strong
attacks, jumps, parries, Blade Mode, lock-on and camera turns. Same seed, same
script."""
import random
import sys

seed, secs = int(sys.argv[1]), float(sys.argv[2])
t = float(sys.argv[3]) if len(sys.argv) > 3 else 0.5
r = random.Random(seed)
out = [f"# fuzz seed {seed}, {secs} s"]
MOVES = ["W", "S", "A", "D", "W A", "W D", "S A", "S D"]


def ev(a, b, keys):
    out.append(f"{a:.2f}-{b:.2f} {keys}" if b > a + 0.017 else f"{a:.2f} {keys}")


while t < secs:
    kind = r.choices(
        ["move", "run", "combo", "strong", "jump", "parry", "blade", "lock", "cam", "idle"],
        [3, 2, 4, 2, 1, 3, 1, 1, 1, 1],
    )[0]
    d = r.uniform(0.4, 1.6)
    if kind == "move":
        ev(t, t + d, r.choice(MOVES))
    elif kind == "run":
        ev(t, t + d * 1.5, r.choice(MOVES) + " Ctrl")
        d *= 1.5
    elif kind == "combo":
        n = r.randint(1, 6)
        gap = r.uniform(0.2, 0.45)
        for i in range(n):
            ev(t + i * gap, t + i * gap, r.choice(["LMB", "LMB", "LMB", "RMB"]))
        d = n * gap + 0.2
    elif kind == "strong":
        ev(t, t + r.choice([0.0, 0.6]), "RMB")
    elif kind == "jump":
        ev(t, t, "Space")
        if r.random() < 0.6:
            ev(t + 0.35, t + 0.35, r.choice(["LMB", "RMB"]))
    elif kind == "parry":
        # Toward the camera's forward (+ the light attack): the parry.
        ev(t, t + 0.3, "W")
        ev(t + 0.05, t + 0.05, "LMB")
        d = 0.45
    elif kind == "blade":
        ev(t, t + d, "Shift")
        for i in range(int(d / 0.15)):
            ev(t + 0.1 + i * 0.15, t + 0.1 + i * 0.15, "LMB")
        ev(t + 0.1, t + d, f"mouse {r.randint(-6, 6)} {r.randint(-4, 4)}")
    elif kind == "lock":
        ev(t, t, "C")
    elif kind == "cam":
        ev(t, t + d, f"mouse {r.randint(-10, 10)} {r.randint(-2, 2)}")
    t += d + r.uniform(0.0, 0.25)
print("\n".join(out))
