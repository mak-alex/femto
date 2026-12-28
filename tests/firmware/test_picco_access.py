"""Exercise udev setup on a temporary tree. Never access a real serial port."""
from contextlib import redirect_stdout
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
from io import StringIO
from pathlib import Path
import tempfile
import unittest
from unittest.mock import call, patch


SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "picco-access"
LOADER = SourceFileLoader("picco_access", str(SCRIPT))
access = module_from_spec(spec_from_loader(LOADER.name, LOADER))
LOADER.exec_module(access)
SERIAL = "02:AB:CD:EF:12:34"


class PiccoAccess(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        dev, tty, rules = root / "dev", root / "tty", root / "rules"
        for folder in [dev / "serial/by-id", tty, rules]:
            folder.mkdir(parents=True)
        self.node = dev / "ttyACM12"
        self.node.touch()
        self.usb = root / "usb"
        device = self.usb / "1:1.0/tty" / self.node.name
        device.mkdir(parents=True)
        (device / "dev").write_text("166:12\n")
        (tty / self.node.name).symlink_to(device)
        for key, value in [("idVendor", "303a"), ("idProduct", "1001"), ("serial", SERIAL)]:
            (self.usb / key).write_text(value + "\n")
        self.by_id = dev / access.BY_ID.replace("*", SERIAL)
        self.by_id.symlink_to(self.node)
        self.enterContext(patch.multiple(access, DEV=dev, TTY=tty, RULES=rules, OTHER_RULES=[]))
        self.enterContext(patch.object(access, "device_number", return_value="166:12"))
        self.uid = self.enterContext(patch.object(access.os, "geteuid", return_value=0))
        self.udev = self.enterContext(patch.object(access.subprocess, "run"))
        self.rule = rules / "70-folioink-picco-02abcdef1234.rules"
        self.output = self.enterContext(redirect_stdout(StringIO()))

    def test_install_twice_show_and_remove_touch_only_this_serial(self):
        access.run("install", None)
        rule = self.rule.read_text()
        self.assertIn('SUBSYSTEM=="tty", KERNEL=="ttyACM[0-9]*"', rule)
        self.assertIn('ATTRS{idVendor}=="303a", ATTRS{idProduct}=="1001"', rule)
        self.assertIn(f'ATTRS{{serial}}=="{SERIAL}", TAG+="uaccess"', rule)
        self.assertNotIn("MODE=", rule)
        self.assertNotIn("GROUP=", rule)
        before = self.rule.stat().st_mtime_ns
        access.run("install", self.node)
        self.assertEqual(before, self.rule.stat().st_mtime_ns)
        self.uid.return_value = 1000
        access.run("show", None)
        self.assertIn(SERIAL, self.output.getvalue())
        self.uid.return_value = 0
        access.run("remove", None)
        access.run("remove", None)
        self.assertFalse(self.rule.exists())
        env = {"PATH": "/usr/sbin:/usr/bin:/sbin:/bin"}
        self.assertEqual(self.udev.call_args_list, [
            call(["/usr/bin/udevadm", "control", "--reload"], check=True, env=env),
            call(["/usr/bin/udevadm", "trigger", "--action=change", "--settle",
                  "--subsystem-match=tty", "--sysname-match=ttyACM12"], check=True, env=env),
        ] * 3)

    def test_ambiguous_or_missing_alias_needs_an_explicit_port(self):
        second = self.by_id.with_name(self.by_id.name.replace(SERIAL, "another"))
        second.symlink_to(self.node)
        with self.assertRaisesRegex(ValueError, "--port"):
            access.run("install", None)
        self.by_id.unlink()
        second.unlink()
        with self.assertRaisesRegex(ValueError, "--port"):
            access.run("install", None)
        self.udev.assert_not_called()
        self.assertEqual(access.identify(self.node), (self.node, SERIAL))

    def test_unverified_device_cannot_create_a_rule(self):
        for key, bad in [("idVendor", "303b"), ("idProduct", "1234"),
                         ("serial", "aa:bb"), ("serial", '01:02:03:04:05:06", TAG+="other'),
                         ("serial", "01:02:03:04:05:06\n\n"), ("serial", "*")]:
            attr = self.usb / key
            saved = attr.read_text()
            attr.write_text(bad + "\n")
            with self.assertRaises(ValueError):
                access.run("install", None)
            attr.write_text(saved)
        access.device_number.return_value = "166:99"
        with self.assertRaises(ValueError):
            access.run("install", self.node)
        self.udev.assert_not_called()
        self.assertFalse(self.rule.exists())

    def test_foreign_files_and_symlinks_are_never_changed(self):
        self.rule.write_text("custom rule\n")
        for action in ("install", "remove"):
            with self.assertRaises(ValueError):
                access.run(action, None)
        self.assertEqual(self.rule.read_text(), "custom rule\n")
        self.rule.unlink()
        self.rule.symlink_to(self.rule.parent / "other")
        for action in ("install", "remove"):
            with self.assertRaises(ValueError):
                access.run(action, None)
        self.assertTrue(self.rule.is_symlink())
        self.udev.assert_not_called()

    def test_active_port_is_rechecked_after_reload(self):
        def replace(*args, **kwargs):
            (self.usb / "serial").write_text("02:00:AA:01:BB:23\n")

        self.udev.side_effect = replace
        with self.assertRaises(ValueError):
            access.run("install", None)
        self.udev.assert_called_once()

    def test_unprivileged_show_and_install_do_not_write(self):
        self.uid.return_value = 1000
        access.run("show", None)
        with self.assertRaisesRegex(ValueError, "sudo"):
            access.run("install", None)
        self.assertFalse(self.rule.exists())
        self.udev.assert_not_called()


if __name__ == "__main__":
    unittest.main()
