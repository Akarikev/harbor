import Clutter from 'gi://Clutter';
import GObject from 'gi://GObject';
import St from 'gi://St';

import {Spinner} from 'resource:///org/gnome/shell/ui/animation.js';

import * as Format from '../format.js';
import {Status} from '../state.js';
import {
    CENTRED, forceStopPill, icon, iconButton, plainBox, setText, stopPill,
} from './widgets.js';

export const RowActions = GObject.registerClass(
class HarborRowActions extends St.BoxLayout {
    _init(directory, port, handlers) {
        super._init({style_class: 'harbor-side', ...CENTRED});
        this._directory = directory;
        this._port = port;
        this._handlers = handlers;
        this._status = null;
        this._usage = null;
        this._cpu = null;
        this._memory = null;
    }

    setUsage(usage) {
        if (this._usage?.cpu === usage.cpu && this._usage.memory === usage.memory)
            return;
        this._usage = usage;
        this._showUsage();
    }

    setStatus(status) {
        if (this._status === status)
            return;
        const focus = global.stage.get_key_focus();
        const hadFocus = focus !== null && this.contains(focus);
        this._status = status;
        this._cpu = null;
        this._memory = null;
        this.destroy_all_children();
        for (const child of this._createChildren(status))
            this.add_child(child);
        this._showUsage();
        if (hadFocus)
            this._restoreFocus();
    }

    _restoreFocus() {
        const button = this.get_children().find(child => child.can_focus);
        if (button)
            button.grab_key_focus();
        else
            this._handlers.focusRow();
    }

    _createChildren(status) {
        switch (status) {
        case Status.ASKING:
            return [this._stopPill(), this._forceStopPill()];
        case Status.STOPPING:
            return [note('Stopping'), spinner()];
        case Status.RUNNING:
            return [note('Still running'), this._forceStopPill()];
        case Status.FAILED:
            return [note("Couldn't stop"), this._askButton()];
        default:
            return [
                this._createUsage(),
                this._openButton(),
                this._port.stoppable ? this._askButton() : this._lock(),
            ];
        }
    }

    _stopPill() {
        return stopPill(() => this._handlers.stop(false));
    }

    _forceStopPill() {
        return forceStopPill(() => this._handlers.stop(true));
    }

    _askButton() {
        return iconButton(
            this._directory, 'harbor-stop', `Stop :${this._port.port}`, this._handlers.ask);
    }

    _openButton() {
        return iconButton(
            this._directory, 'harbor-open', `Open :${this._port.port} in browser`,
            this._handlers.openInBrowser);
    }

    _lock() {
        return new St.Bin({
            style_class: 'harbor-icon-space harbor-lock',
            child: icon(this._directory, 'harbor-lock', {style_class: 'harbor-icon'}),
            accessible_name: `${this._lockReason()}, cannot be stopped`,
            ...CENTRED,
        });
    }

    _lockReason() {
        if (!this._port.own)
            return `Owned by ${this._port.owner}`;
        return this._port.isProtected ? 'Part of your desktop' : 'Process not found';
    }

    _createUsage() {
        const usage = plainBox(Clutter.Orientation.VERTICAL, CENTRED);
        this._cpu = new St.Label({style_class: 'harbor-usage'});
        this._memory = new St.Label({style_class: 'harbor-usage'});
        usage.add_child(this._cpu);
        usage.add_child(this._memory);
        return usage;
    }

    _showUsage() {
        if (!this._cpu || !this._usage)
            return;
        const {cpu, memory} = this._usage;
        setText(this._cpu, Format.cpu(cpu));
        setText(this._memory, this._port.pid ? Format.memory(memory) : '');
    }
});

function note(text) {
    return new St.Label({style_class: 'harbor-note', text, ...CENTRED});
}

function spinner() {
    const child = new Spinner(16);
    child.play();
    return new St.Bin({style_class: 'harbor-icon-space', child, ...CENTRED});
}
