import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const INTERFACE = `<node><interface name="test.Driver">
  <method name="Run"><arg type="s" direction="in"/><arg type="s" direction="out"/></method>
</interface></node>`;

const wait = milliseconds => new Promise(resolve =>
    GLib.timeout_add(GLib.PRIORITY_DEFAULT, milliseconds, () => {
        resolve();
        return GLib.SOURCE_REMOVE;
    }));

export default class Driver extends Extension {
    enable() {
        const seat = Clutter.get_default_backend().get_default_seat();
        this._pointer = seat.create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
        this._keyboard = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        this._object = Gio.DBusExportedObject.wrapJSObject(INTERFACE, this);
        this._object.export(Gio.DBus.session, '/test/Driver');
        this._name = Gio.DBus.session.own_name('test.Driver', Gio.BusNameOwnerFlags.NONE, null, null);
    }

    disable() {
        Gio.DBus.session.unown_name(this._name);
        this._object.unexport();
    }

    async RunAsync([code], invocation) {
        try {
            const run = new Function('t', `return (async () => {${code}})()`);
            const result = await run(this._tools());
            invocation.return_value(new GLib.Variant('(s)', [JSON.stringify(result ?? null)]));
        } catch (error) {
            invocation.return_dbus_error('test.Driver.Error', `${error}\n${error.stack}`);
        }
    }

    _tools() {
        const all = actor => [actor, ...actor.get_children().flatMap(all)];
        const indicator = Main.panel.statusArea['harbor@io.harbor.app'];
        const find = test => [indicator?.menu.actor, indicator?.menu.panel].filter(Boolean)
            .flatMap(all).filter(actor => actor.mapped && test(actor));
        const press = async (key, down) => {
            this._keyboard.notify_keyval(GLib.get_monotonic_time(), key,
                down ? Clutter.KeyState.PRESSED : Clutter.KeyState.RELEASED);
            await wait(20);
        };
        const laidOut = async actor => {
            while (!actor.has_allocation())
                await wait(10);
        };
        const move = async actor => {
            await laidOut(actor);
            const box = actor.get_transformed_extents();
            this._pointer.notify_absolute_motion(GLib.get_monotonic_time(),
                box.origin.x + box.size.width / 2, box.origin.y + box.size.height / 2);
            await wait(30);
        };
        const click = async actor => {
            await move(actor);
            for (const state of [Clutter.ButtonState.PRESSED, Clutter.ButtonState.RELEASED]) {
                this._pointer.notify_button(
                    GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, state);
                await wait(30);
            }
        };
        const clickAt = async (x, y) => {
            this._pointer.notify_absolute_motion(GLib.get_monotonic_time(), x, y);
            await wait(30);
            for (const state of [Clutter.ButtonState.PRESSED, Clutter.ButtonState.RELEASED]) {
                this._pointer.notify_button(
                    GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, state);
                await wait(30);
            }
        };
        const drag = async (actor, x, y) => {
            await move(actor);
            const box = actor.get_transformed_extents();
            const [left, top] = [
                box.origin.x + box.size.width / 2, box.origin.y + box.size.height / 2];
            this._pointer.notify_button(GLib.get_monotonic_time(),
                Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
            await wait(30);
            for (let step = 1; step <= 5; step++) {
                this._pointer.notify_absolute_motion(GLib.get_monotonic_time(),
                    left + x * step / 5, top + y * step / 5);
                await wait(20);
            }
            this._pointer.notify_button(GLib.get_monotonic_time(),
                Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
            await wait(60);
        };
        const scroll = async (actor, direction) => {
            await move(actor);
            this._pointer.notify_discrete_scroll(
                GLib.get_monotonic_time(), direction, Clutter.ScrollSource.WHEEL);
            await wait(60);
        };
        return {
            Main, Clutter, St, Gio, GLib, indicator, find, press, move, click, clickAt, drag, scroll, wait,
            named: name => find(actor => actor.accessible_name === name)[0],
            texts: () => find(actor => actor instanceof Clutter.Text).map(actor => actor.text),
            key: async key => {
                await press(key, true);
                await press(key, false);
            },
            screenshot: async path => {
                const stream = Gio.File.new_for_path(path).replace(
                    null, false, Gio.FileCreateFlags.NONE, null);
                const shot = new Shell.Screenshot();
                await new Promise((resolve, reject) => {
                    shot.screenshot(false, stream, (_source, result) => {
                        try {
                            resolve(shot.screenshot_finish(result));
                        } catch (error) {
                            reject(error);
                        }
                    });
                });
                stream.close(null);
            },
        };
    }
}
