# SPDX-License-Identifier: GPL-3.0-only
"""Offline checks of packaging/ci/vrr-modes-live.py: parsers and verdicts."""

from pathlib import Path
import runpy
import unittest

ROOT = Path(__file__).resolve().parents[3]
V = runpy.run_path(str(ROOT / "packaging/ci/vrr-modes-live.py"), run_name="vrr_modes")

KDL = '''output "DP-1" enabled=#true {
  adaptive_sync_support #true
  adaptive_sync #true
}
output "HDMI-A-1" enabled=#true {
  description make="Technical Concepts Ltd" model="Beyond TV"
  adaptive_sync_support "requires_modeset"
  adaptive_sync "automatic"
  modes {
    mode 3840 2160 120000 current=#true
    mode 3840 2160 60000 preferred=#true
  }
}
'''

CONNECTORS = ("id\tencoder\tstatus\t\tname\t\tsize (mm)\tmodes\tencoders\n"
              "162\t161\tconnected\tHDMI-A-1       \t1210x680\t\t39\t161\n"
              "170\t0\tdisconnected\tDP-1\t0x0\t\t0\t171\n")
ENCODERS = ("Encoders:\nid\tcrtc\ttype\tpossible crtcs\tpossible clones\t\n"
            "142\t0\tTMDS\t0x0000000f\t0x00000001\n161\t123\tTMDS\t0x0000000f\t0x00000004\n")
PROPS = ("CRTCs:\nid\tfb\tpos\tsize\n"
         "123\t189\t(0,0)\t(3840x2160)\n  #0 3840x2160 120.00 3840 4016\n  props:\n"
         "\t24 ACTIVE:\n\t\tflags: range\n\t\tvalues: 0 1\n\t\tvalue: 1\n"
         "\t25 VRR_ENABLED:\n\t\tflags: range\n\t\tvalues: 0 1\n\t\tvalue: 1\n"
         "129\t0\t(0,0)\t(0x0)\n  props:\n"
         "\t25 VRR_ENABLED:\n\t\tflags: range\n\t\tvalues: 0 1\n\t\tvalue: 0\n"
         "Planes:\nid\tcrtc\n83\t123\n  props:\n\t25 VRR_ENABLED:\n\t\tvalue: 0\n")


class Parsers(unittest.TestCase):
    def test_kdl_reads_only_the_named_output(self):
        s = V["parse_kdl"](KDL, "HDMI-A-1")
        self.assertEqual(s, {"found": True, "adaptive_sync": "automatic",
                             "support": "requires_modeset", "mode": [3840, 2160, 120000]})
        d = V["parse_kdl"](KDL, "DP-1")
        self.assertEqual((d["adaptive_sync"], d["support"]), ("true", "supported"))
        self.assertFalse(V["parse_kdl"](KDL, "HDMI-A-2")["found"])

    def test_crtc_and_vrr_enabled(self):
        crtc = V["crtc_of"](CONNECTORS, ENCODERS, "HDMI-A-1")
        self.assertEqual(crtc, 123)
        self.assertIsNone(V["crtc_of"](CONNECTORS, ENCODERS, "DP-1"))
        self.assertEqual(V["vrr_enabled"](PROPS, 123), 1)
        self.assertEqual(V["vrr_enabled"](PROPS, 129), 0)
        self.assertIsNone(V["vrr_enabled"](PROPS, 999))


class Verdicts(unittest.TestCase):
    j = staticmethod(V["judge"])

    def kdl(self, mode):
        return {"adaptive_sync": mode}

    def test_on_and_off(self):
        self.assertEqual(self.j("true", 0, self.kdl("true"), 1, None, [])[0], "pass")
        self.assertEqual(self.j("true", 0, self.kdl("true"), 0, None, [])[0], "fail")
        self.assertEqual(self.j("false", 0, self.kdl("false"), 0, None, [])[0], "pass")
        self.assertEqual(self.j("false", 0, self.kdl("false"), 1, None, [])[0], "fail")
        self.assertEqual(self.j("false", 1, self.kdl("true"), 1, None, [])[0], "fail")

    def test_automatic_applied(self):
        self.assertEqual(self.j("automatic", 0, self.kdl("automatic"), 0, 1, [])[0], "pass")
        # VRR on while on the desktop, or never on in fullscreen: not automatic
        self.assertEqual(self.j("automatic", 0, self.kdl("automatic"), 1, 1, [])[0], "fail")
        self.assertEqual(self.j("automatic", 0, self.kdl("automatic"), 0, 0, [])[0], "fail")

    def test_automatic_never_aliased_to_on(self):
        self.assertEqual(self.j("automatic", 0, self.kdl("true"), 1, 1, [])[0], "fail")
        refused = ["VRR mode refused output=HDMI-A-1 requested=automatic reason=..."]
        self.assertEqual(self.j("automatic", 1, self.kdl("false"), 0, None, refused)[0], "refused")
        self.assertEqual(self.j("automatic", 1, self.kdl("true"), 1, None, refused)[0], "fail")
        # the old generic error, without a reason, is not good enough
        old = ["Failed to apply config. Resetting: Requested VRR mode unsupported"]
        self.assertEqual(self.j("automatic", 1, self.kdl("false"), 0, None, old)[0], "fail")


if __name__ == "__main__":
    unittest.main()
