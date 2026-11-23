#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
HiroVPN Status Notifier Item (AppIndicator / System Tray) Service
Exposes org.kde.StatusNotifierItem over D-Bus for GNOME Top Bar / AppIndicator.
"""
import sys
import os
import signal
import dbus
import dbus.service
import dbus.mainloop.glib
from gi.repository import GLib

STATUS_CONNECTED = "connected"
STATUS_DISCONNECTED = "disconnected"

ICON_CONNECTED = "app.hirovpn.client-connected"
ICON_DISCONNECTED = "app.hirovpn.client-disconnected"


class HiroStatusNotifierItem(dbus.service.Object):
    def __init__(self, bus, service_name, object_path):
        super().__init__(bus, object_path)
        self.status = STATUS_DISCONNECTED
        self.icon_name = ICON_DISCONNECTED
        self.title = "HiroVPN"
        self.tooltip_sub = "VPN Disconnected"
        self._register_with_watcher(bus, service_name)

    def _register_with_watcher(self, bus, service_name):
        try:
            watcher = bus.get_object("org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher")
            iface = dbus.Interface(watcher, "org.kde.StatusNotifierWatcher")
            iface.RegisterStatusNotifierItem(service_name)
        except Exception as e:
            print(f"[Tray] Watcher registration warning: {e}", file=sys.stderr)

    # ---------------- D-Bus Properties ----------------
    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="ss", out_signature="v")
    def Get(self, interface_name, property_name):
        return self.GetAll(interface_name).get(property_name, "")

    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface_name):
        if interface_name == "org.kde.StatusNotifierItem":
            return {
                "Category": "ApplicationStatus",
                "Id": "hirovpn",
                "Title": self.title,
                "Status": "Active",
                "IconName": self.icon_name,
                "OverlayIconName": "",
                "AttentionIconName": self.icon_name,
                "AttentionMovieName": "",
                "ToolTip": dbus.Struct(
                    (self.icon_name, dbus.Array([], signature="ia(iiay)"), "HiroVPN", self.tooltip_sub),
                    signature="sa(iiay)ss",
                ),
                "ItemIsMenu": False,
            }
        return {}

    # ---------------- StatusNotifierItem Methods & Signals ----------------
    @dbus.service.signal("org.kde.StatusNotifierItem")
    def NewIcon(self):
        pass

    @dbus.service.signal("org.kde.StatusNotifierItem")
    def NewToolTip(self):
        pass

    @dbus.service.signal("org.kde.StatusNotifierItem")
    def NewStatus(self, status):
        pass

    @dbus.service.method("org.kde.StatusNotifierItem", in_signature="ii")
    def Activate(self, x, y):
        # Notify main app window to raise
        print("ACTION:ACTIVATE", flush=True)

    @dbus.service.method("org.kde.StatusNotifierItem", in_signature="ii")
    def SecondaryActivate(self, x, y):
        print("ACTION:TOGGLE", flush=True)

    @dbus.service.method("org.kde.StatusNotifierItem", in_signature="s")
    def UpdateStatus(self, new_status):
        new_status = new_status.strip().lower()
        if new_status == STATUS_CONNECTED:
            self.status = STATUS_CONNECTED
            self.icon_name = ICON_CONNECTED
            self.tooltip_sub = "VPN Protected (Connected)"
        else:
            self.status = STATUS_DISCONNECTED
            self.icon_name = ICON_DISCONNECTED
            self.tooltip_sub = "VPN Disconnected"

        self.NewIcon()
        self.NewToolTip()
        self.NewStatus("Active")


def main():
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()

    service_name = "org.kde.StatusNotifierItem-hirovpn"
    bus_name = dbus.service.BusName(service_name, bus)
    item = HiroStatusNotifierItem(bus, service_name, "/StatusNotifierItem")

    # Read status updates from stdin asynchronously
    def on_stdin_data(source, condition):
        line = sys.stdin.readline()
        if not line:
            return False
        cmd = line.strip().split()
        if not cmd:
            return True
        if cmd[0] == "STATUS" and len(cmd) > 1:
            item.UpdateStatus(cmd[1])
        elif cmd[0] == "QUIT":
            loop.quit()
            return False
        return True

    GLib.io_add_watch(sys.stdin, GLib.IO_IN, on_stdin_data)

    loop = GLib.MainLoop()
    signal.signal(signal.SIGINT, lambda s, f: loop.quit())
    signal.signal(signal.SIGTERM, lambda s, f: loop.quit())

    print("READY", flush=True)
    loop.run()


if __name__ == "__main__":
    main()
