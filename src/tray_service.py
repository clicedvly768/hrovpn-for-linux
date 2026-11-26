#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
HiroVPN Status Notifier Item (AppIndicator / System Tray) Service
Exposes org.kde.StatusNotifierItem over D-Bus for GNOME Top Bar / AppIndicator.
"""
import os
import signal
import sys
import dbus
import dbus.mainloop.glib
import dbus.service
from gi.repository import GLib

STATUS_CONNECTED = "connected"
STATUS_DISCONNECTED = "disconnected"

ICON_CONNECTED = "app.hirovpn.client-connected-symbolic"
ICON_DISCONNECTED = "app.hirovpn.client-disconnected-symbolic"


def emit(msg):
    try:
        print(msg, flush=True)
    except BrokenPipeError:
        pass


class HiroStatusNotifierItem(dbus.service.Object):
    def __init__(self, bus, service_name, object_path, icon_theme_path=""):
        super().__init__(bus, object_path)
        self.bus = bus
        self.service_name = service_name
        self.status = STATUS_DISCONNECTED
        self.icon_name = ICON_DISCONNECTED
        self.icon_theme_path = icon_theme_path
        self.title = "HiroVPN"
        self.tooltip_sub = "VPN Disconnected"
        self._register_with_watcher()

    def _register_with_watcher(self):
        try:
            watcher = self.bus.get_object(
                "org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher"
            )
            iface = dbus.Interface(watcher, "org.kde.StatusNotifierWatcher")
            iface.RegisterStatusNotifierItem(self.service_name)
        except Exception as e:
            print(f"Watcher registration warning: {e}", file=sys.stderr, flush=True)

    # ---------------- D-Bus Properties ----------------
    @dbus.service.method(
        "org.freedesktop.DBus.Properties", in_signature="ss", out_signature="v"
    )
    def Get(self, interface_name, property_name):
        return self.GetAll(interface_name).get(property_name, "")

    @dbus.service.method(
        "org.freedesktop.DBus.Properties", in_signature="s", out_signature="a{sv}"
    )
    def GetAll(self, interface_name):
        if interface_name == "org.kde.StatusNotifierItem":
            props = {
                "Category": "ApplicationStatus",
                "Id": "hirovpn",
                "Title": self.title,
                "Status": "Active",
                "IconName": self.icon_name,
                "OverlayIconName": "",
                "AttentionIconName": self.icon_name,
                "AttentionMovieName": "",
                "ToolTip": dbus.Struct(
                    (
                        self.icon_name,
                        dbus.Array([], signature="ia(iiay)"),
                        "HiroVPN",
                        self.tooltip_sub,
                    ),
                    signature="sa(iiay)ss",
                ),
                "ItemIsMenu": False,
            }
            if self.icon_theme_path:
                props["IconThemePath"] = self.icon_theme_path
            return props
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
        emit("ACTION:ACTIVATE")

    @dbus.service.method("org.kde.StatusNotifierItem", in_signature="ii")
    def SecondaryActivate(self, x, y):
        emit("ACTION:TOGGLE")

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

    icon_theme_path = os.environ.get("HIROVPN_ICON_THEME_PATH", "").strip()
    service_name = "org.kde.StatusNotifierItem-hirovpn"
    _bus_name = dbus.service.BusName(service_name, bus)
    item = HiroStatusNotifierItem(
        bus, service_name, "/StatusNotifierItem", icon_theme_path=icon_theme_path
    )

    def on_name_owner_changed(name, old_owner, new_owner):
        if name == "org.kde.StatusNotifierWatcher" and new_owner:
            item._register_with_watcher()

    bus.add_signal_receiver(
        on_name_owner_changed,
        signal_name="NameOwnerChanged",
        dbus_interface="org.freedesktop.DBus",
        path="/org/freedesktop/DBus",
        arg0="org.kde.StatusNotifierWatcher",
    )

    loop = GLib.MainLoop()

    def on_stdin_data(_source, _condition):
        try:
            line = sys.stdin.readline()
        except Exception:
            loop.quit()
            return False

        if not line:
            loop.quit()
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

    GLib.io_add_watch(sys.stdin, GLib.IO_IN | GLib.IO_HUP, on_stdin_data)

    signal.signal(signal.SIGINT, lambda _s, _f: loop.quit())
    signal.signal(signal.SIGTERM, lambda _s, _f: loop.quit())

    emit("READY")
    loop.run()


if __name__ == "__main__":
    main()
