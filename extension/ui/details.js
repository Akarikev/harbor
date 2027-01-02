import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as Format from '../format.js';
import {CommandBox} from './commandBox.js';
import {SelectableLabel} from './selectableLabel.js';
import {showFullTextOnHover} from './tooltip.js';
import {CENTRED, column, makeVertical, setStyleClass, setText} from './widgets.js';

export const Details = GObject.registerClass(
class HarborDetails extends St.BoxLayout {
    _init(directory) {
        super._init({style_class: 'harbor-details', x_expand: true, clip_to_allocation: true});
        makeVertical(this);
        this._command = new CommandBox(directory, 'Copy command');
        this.add_child(this._command);

        this._facts = new Map();
        const facts = column({style_class: 'harbor-facts', x_expand: true});
        for (const name of ['Address', 'Path', 'PID', 'Running', 'Energy', 'Owner'])
            facts.add_child(this._createFact(name));
        this.add_child(facts);
    }

    _createFact(name) {
        const line = new St.BoxLayout({x_expand: true});
        const value = new SelectableLabel({
            style_class: 'harbor-value',
            x_expand: true,
            ...CENTRED,
        });
        line.add_child(new St.Label({style_class: 'harbor-fact', text: name, ...CENTRED}));
        line.add_child(value);
        showFullTextOnHover(value, [value]);
        this._facts.set(name, {line, value});
        return line;
    }

    update(port, usage) {
        const home = GLib.get_home_dir();
        this._command.setCommand(port.command, Format.command(port.command, home));
        this._command.visible = port.command !== '';
        this._setFact('Address', Format.address(port.addresses, port.port));
        this._setFact('Path', Format.path(port.path, home));
        this._setFact('PID', port.pid ? `${port.pid}` : '');
        this._setFact('Running', port.pid ? Format.age(port.started, Date.now() / 1000) : '');
        const energy = Format.energy(usage.cpu);
        this._setFact('Energy', port.pid ? energy : '');
        const {value} = this._facts.get('Energy');
        for (const level of ['Low', 'Medium', 'High'])
            setStyleClass(value, `harbor-${level.toLowerCase()}`, energy === level);
        this._setFact('Owner', port.own ? '' : port.owner);
    }

    _setFact(name, text) {
        const {line, value} = this._facts.get(name);
        setText(value, text);
        line.visible = text !== '';
    }
});
