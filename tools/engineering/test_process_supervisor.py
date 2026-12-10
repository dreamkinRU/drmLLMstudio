import os
import threading
import time
import unittest
from process_supervisor import supervise, UncertainExecution


def identify(cancel):
    return {"pid": os.getpid()}


def hang(cancel):
    while True:
        time.sleep(0.1)


def abrupt_exit(cancel):
    os._exit(7)


class SupervisorTests(unittest.TestCase):
    def test_separate_process(self):
        self.assertNotEqual(supervise(identify, (), threading.Event())["pid"], os.getpid())

    def test_pre_cancel(self):
        cancel = threading.Event()
        cancel.set()
        self.assertEqual(supervise(identify, (), cancel)["status"], "cancelled")

    def test_forced_stop(self):
        cancel = threading.Event()
        timer = threading.Timer(0.5, cancel.set)
        timer.start()
        try:
            with self.assertRaises(UncertainExecution):
                supervise(hang, (), cancel, grace=0.1)
        finally:
            timer.cancel()
            timer.join()

    def test_abrupt_exit(self):
        with self.assertRaises(UncertainExecution):
            supervise(abrupt_exit, (), threading.Event())
