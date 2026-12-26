#!/usr/bin/python3
"""run.py NAME SCRIPTFILE: start the system disk normally, run the script inside as root, show what it said"""
import sys; from vm import *
v = VM(sys.argv[1], open(sys.argv[2]).read()); time.sleep(4); v.shot("menu"); b, l = v.wait(500); print(b); print(l); v.shot("end"); v.off()
