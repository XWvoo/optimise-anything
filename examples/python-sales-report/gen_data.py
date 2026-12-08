"""Generate a deterministic orders.csv for the demo (same file every time)."""
import random
import sys

rng = random.Random(42)
rows = int(sys.argv[1]) if len(sys.argv) > 1 else 6000
customers = [f"C{n:04d}" for n in range(400)]

with open("orders.csv", "w", encoding="utf-8") as f:
    f.write("order_id,customer,month,amount_cents\n")
    for i in range(rows):
        # ~2% duplicate order ids on purpose
        order_id = f"O{rng.randrange(i + 1):06d}" if rng.random() < 0.02 else f"O{i:06d}"
        f.write(f"{order_id},{rng.choice(customers)},2026-{rng.randint(1, 12):02d},{rng.randint(100, 50000)}\n")
