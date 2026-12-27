import json, math, random, socket, sys, time

seconds = float(sys.argv[1])
bots = []
for slot, port in ((0, 5556), (1, 5557)):
    link = socket.create_connection(("127.0.0.1", port), timeout=5)
    link.setblocking(False)
    link.sendall((json.dumps({"claim": [0, 1]}) + "\n").encode())
    bots.append((slot, link))
start = time.time()
rng = random.Random(7)
move = {0: 1, 1: -1}
while time.time() - start < seconds:
    t = time.time() - start
    for slot, link in bots:
        if rng.random() < 0.02:
            move[slot] = rng.choice([-1, -1, 1, 1, 0])
        order = {"id": slot, "mx": move[slot], "jp": int(rng.random() < 0.06), "at": int(t * 4 % 1 < 0.5), "bl": 0,
                 "th": int(rng.random() < 0.002), "ax": move[slot] or 1, "ay": rng.uniform(-0.2, 0.3)}
        try:
            for number in (0, 1):
                link.sendall((json.dumps({**order, "id": number}) + "\n").encode())
        except BlockingIOError:
            pass
        try:
            while link.recv(65536):
                pass
        except BlockingIOError:
            pass
    time.sleep(1 / 30)
