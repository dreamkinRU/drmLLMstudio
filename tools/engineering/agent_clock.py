import time

def wall_seconds():
    return time.time_ns() // 1_000_000_000
