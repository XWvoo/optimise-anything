"""Sales report: totals per customer, top customers, monthly revenue, duplicates."""
import sys


def read_orders(path):
    orders = []
    f = open(path, encoding="utf-8")
    lines = f.readlines()
    f.close()
    first = True
    for line in lines:
        if first:
            first = False
            continue
        line = line.strip()
        if line == "":
            continue
        parts = line.split(",")
        order = {}
        order["order_id"] = parts[0]
        order["customer"] = parts[1]
        order["month"] = parts[2]
        order["amount_cents"] = int(parts[3])
        orders.append(order)
    return orders


def customer_totals(orders):
    customers = []
    for o in orders:
        if o["customer"] not in customers:
            customers.append(o["customer"])
    totals = []
    for c in customers:
        total = 0
        for o in orders:
            if o["customer"] == c:
                total = total + o["amount_cents"]
        totals.append((c, total))
    return totals


def top_customers(totals, n):
    result = []
    remaining = list(totals)
    for i in range(n):
        if len(remaining) == 0:
            break
        best = remaining[0]
        for t in remaining:
            if t[1] > best[1]:
                best = t
        result.append(best)
        remaining.remove(best)
    return result


def monthly_revenue(orders):
    months = []
    for o in orders:
        if o["month"] not in months:
            months.append(o["month"])
    months.sort()
    revenue = []
    for m in months:
        total = 0
        for o in orders:
            if o["month"] == m:
                total = total + o["amount_cents"]
        revenue.append((m, total))
    return revenue


def duplicate_ids(orders):
    seen = []
    dups = []
    for o in orders:
        if o["order_id"] in seen:
            if o["order_id"] not in dups:
                dups.append(o["order_id"])
        else:
            seen.append(o["order_id"])
    dups.sort()
    return dups


def money(cents):
    return "$" + str(cents // 100) + "." + str(cents % 100).zfill(2)


def main():
    if len(sys.argv) < 2:
        print("usage: report.py ORDERS.csv", file=sys.stderr)
        sys.exit(2)
    orders = read_orders(sys.argv[1])
    totals = customer_totals(orders)

    print("orders: " + str(len(orders)))
    print("customers: " + str(len(totals)))
    grand = 0
    for t in totals:
        grand = grand + t[1]
    print("revenue: " + money(grand))

    print("")
    print("top 5 customers:")
    top = top_customers(totals, 5)
    rank = 1
    for t in top:
        print("  " + str(rank) + ". " + t[0] + "  " + money(t[1]))
        rank = rank + 1

    print("")
    print("monthly revenue:")
    for m in monthly_revenue(orders):
        print("  " + m[0] + "  " + money(m[1]))

    print("")
    dups = duplicate_ids(orders)
    print("duplicate order ids: " + str(len(dups)))
    for d in dups[:5]:
        print("  " + d)


if __name__ == "__main__":
    main()
