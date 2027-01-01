import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Meta from 'gi://Meta';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const FADE = 120;

export const Panel = GObject.registerClass(
class HarborPanel extends St.Bin {
    _init(surface, popup, settings, button) {
        super._init({
            style_class: 'harbor-panel',
            accessible_name: 'Harbor',
            child: surface,
            reactive: true,
        });
        this._popup = popup;
        this._button = button;
        this._settings = settings;
        this._wanted = settings.get_value('panel-position').deepUnpack();
        this._shown = false;
        this._later = 0;
        this._drag = null;

        this._popup.handle.connectObject(
            'button-press-event', (_handle, event) => this._startDrag(event),
            'motion-event', (_handle, event) => this._moveDrag(event),
            'button-release-event', () => this._endDrag(), this);
        this.connect('key-press-event', (_panel, event) => this._onKeyPress(event));
        this.connect('notify::size', () => this._place());
        Main.layoutManager.connectObject('monitors-changed', () => this._place(), this);
        global.display.connectObject('workareas-changed', () => this._place(), this);
        this.connect('destroy', () => this._onDestroy());
    }

    open() {
        Main.panel.menuManager.activeMenu?.close();
        if (Main.overview.visible)
            this._openAfterOverview();
        else if (!this._shown)
            this._show();
    }

    _openAfterOverview() {
        this._stopWaiting();
        Main.overview.connectObject('hidden', () => {
            Main.overview.disconnectObject(this);
            this._later = global.compositor.get_laters().add(Meta.LaterType.BEFORE_REDRAW, () => {
                this._later = 0;
                this.open();
                return GLib.SOURCE_REMOVE;
            });
        }, this);
        Main.overview.hide();
    }

    _show() {
        this._shown = true;
        this.remove_all_transitions();
        if (!this.get_parent()) {
            this.opacity = 0;
            Main.layoutManager.addChrome(this);
            Main.layoutManager.uiGroup.set_child_below_sibling(
                this, Main.layoutManager.overviewGroup);
            global.focus_manager.add_group(this);
        }
        this._popup.start();
        this._place();
        global.stage.set_key_focus(this);
        global.stage.connectObject(
            'captured-event', (_stage, event) => this._onStageEvent(event),
            'notify::key-focus', () => this._onKeyFocus(), this);
        Main.overview.connectObject('showing', () => this.close(), this);
        this.ease({opacity: 255, duration: FADE, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
    }

    close() {
        if (!this._shown)
            return;
        this._shown = false;
        this._stopWatching();
        const focus = global.stage.get_key_focus();
        if (focus && this.contains(focus))
            global.stage.set_key_focus(null);
        this._endDrag();
        this.ease({
            opacity: 0,
            duration: FADE,
            mode: Clutter.AnimationMode.EASE_OUT_QUAD,
            onComplete: () => {
                this._popup.stop();
                this._removeChrome();
            },
        });
    }

    toggle() {
        if (this._shown)
            this.close();
        else
            this.open();
    }

    moveTo(x, y) {
        this._wanted = [Math.round(x), Math.round(y)];
        this._place();
        this._settings.set_value('panel-position', new GLib.Variant('(ii)', this._wanted));
    }

    release() {
        this._endDrag();
        this._popup.handle.disconnectObject(this);
        this._popup.stop();
        this.child = null;
        this.destroy();
    }

    _place() {
        if (!this.get_stage() || Main.layoutManager.monitors.length === 0)
            return;
        const [, , width, height] = this.get_preferred_size();
        let [x, y] = this._wanted;
        if (x < 0 && y < 0) {
            const {primaryMonitor} = Main.layoutManager;
            x = primaryMonitor.x + (primaryMonitor.width - width) / 2;
            y = primaryMonitor.y + (primaryMonitor.height - height) / 2;
        }
        const area = this._workAreaAt(x + width / 2, y);
        this.set_position(
            Math.round(Math.max(area.x, Math.min(x, area.x + area.width - width))),
            Math.round(Math.max(area.y, Math.min(y, area.y + area.height - height))));
    }

    _workAreaAt(x, y) {
        const beyond = (at, start, length) => Math.max(start - at, 0, at - start - length);
        const distances = Main.layoutManager.monitors.map(monitor => Math.hypot(
            beyond(x, monitor.x, monitor.width), beyond(y, monitor.y, monitor.height)));
        return Main.layoutManager.getWorkAreaForMonitor(
            distances.indexOf(Math.min(...distances)));
    }

    _startDrag(event) {
        if (event.get_button() !== Clutter.BUTTON_PRIMARY ||
            global.stage.get_event_actor(event) !== this._popup.handle)
            return Clutter.EVENT_PROPAGATE;
        const [x, y] = event.get_coords();
        this._drag = {
            grab: global.stage.grab(this._popup.handle),
            offset: [x - this.x, y - this.y],
        };
        return Clutter.EVENT_STOP;
    }

    _moveDrag(event) {
        if (!this._drag)
            return Clutter.EVENT_PROPAGATE;
        const [x, y] = event.get_coords();
        const [left, top] = this._drag.offset;
        this._wanted = [x - left, y - top];
        this._place();
        return Clutter.EVENT_STOP;
    }

    _endDrag() {
        if (!this._drag)
            return Clutter.EVENT_PROPAGATE;
        this._drag.grab.dismiss();
        this._drag = null;
        this.moveTo(this.x, this.y);
        return Clutter.EVENT_STOP;
    }

    _onStageEvent(event) {
        if (event.type() === Clutter.EventType.BUTTON_PRESS ||
            event.type() === Clutter.EventType.TOUCH_BEGIN) {
            const target = global.stage.get_event_actor(event);
            if (!this.contains(target) && !this._button.contains(target))
                this.close();
        }
        return Clutter.EVENT_PROPAGATE;
    }

    _onKeyFocus() {
        const focus = global.stage.get_key_focus();
        const nobody = !focus || focus === global.stage;
        if (nobody ? global.display.focus_window?.appears_focused : !this.contains(focus))
            this.close();
    }

    _onKeyPress(event) {
        if (event.get_key_symbol() === Clutter.KEY_Escape) {
            if (!this._popup.dismiss())
                this.close();
            return Clutter.EVENT_STOP;
        }
        return global.focus_manager.navigate_from_event(event);
    }

    _stopWatching() {
        global.stage.disconnectObject(this);
        this._stopWaiting();
    }

    _stopWaiting() {
        Main.overview.disconnectObject(this);
        if (this._later)
            global.compositor.get_laters().remove(this._later);
        this._later = 0;
    }

    _removeChrome() {
        global.focus_manager.remove_group(this);
        Main.layoutManager.removeChrome(this);
    }

    _onDestroy() {
        this._endDrag();
        this._stopWatching();
        Main.layoutManager.disconnectObject(this);
        global.display.disconnectObject(this);
        if (this.get_parent())
            this._removeChrome();
    }
});
