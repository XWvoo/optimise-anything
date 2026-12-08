"""Sales report: totals per customer, top customers, monthly revenue, duplicates."""
import sys
from collections import Counter


def read_orders(path):
    with open(path, encoding="utf-8") as f:
        next(f, None)  # header
        return [
            {"order_id": p[0], "customer": p[1], "month": p[2], "amount_cents": int(p[3])}
            for p in (line.strip().split(",") for line in f if line.strip())
        ]


def customer_totals(orders):
    totals = {}  # dicts keep first-seen order, like the original list
    for o in orders:
        totals[o["customer"]] = totals.get(o["customer"], 0) + o["amount_cents"]
    return list(totals.items())


def top_customers(totals, n):
    # Stable sort: ties keep their original order, matching the old selection loop.
    return sorted(totals, key=lambda t: t[1], reverse=True)[:n]


def monthly_revenue(orders):
    revenue = {}
    for o in orders:
        revenue[o["month"]] = revenue.get(o["month"], 0) + o["amount_cents"]
    return sorted(revenue.items())


def duplicate_ids(orders):
    counts = Counter(o["order_id"] for o in orders)
    return sorted(i for i, c in counts.items() if c > 1)


def money(cents):
    return f"${cents // 100}.{cents % 100:02d}"


def main():
    if len(sys.argv) < 2:
        print("usage: report.py ORDERS.csv", file=sys.stderr)
        sys.exit(2)
    orders = read_orders(sys.argv[1])
    totals = customer_totals(orders)

    print(f"orders: {len(orders)}")
    print(f"customers: {len(totals)}")
    print(f"revenue: {money(sum(t for _, t in totals))}")

    print("\ntop 5 customers:")
    for rank, (name, total) in enumerate(top_customers(totals, 5), 1):
        print(f"  {rank}. {name}  {money(total)}")

    print("\nmonthly revenue:")
    for month, total in monthly_revenue(orders):
        print(f"  {month}  {money(total)}")

    dups = duplicate_ids(orders)
    print(f"\nduplicate order ids: {len(dups)}")
    for d in dups[:5]:
        print(f"  {d}")


if __name__ == "__main__":
    main()
