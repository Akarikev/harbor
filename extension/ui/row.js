import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as Format from '../format.js';
import {Status} from '../state.js';
import {Details} from './details.js';
import {naturalHeight, reveal} from './reveal.js';
import {RowActions} from './rowActions.js';
import {TaggedName} from './taggedName.js';
import {showFullTextOnHover} from './tooltip.js';
import {
    CENTRED, column, makeVertical, monospace, setStyleClass, setText,
} from './widgets.js';

const DIMMED = 153;
const OPAQUE = 255;

export const Row = GObject.registerClass(
class HarborRow extends St.BoxLayout {
    _init(directory, port, handlers) {
        super._init({style_class: 'harbor-row', x_expand: true});
        makeVertical(this);
        this._directory = directory;
        this._port = port;
        this._details = null;
        this._open = false;
        this._usage = null;
        this._energy = 'measuring';

        this._button = new St.Button({
            style_class: 'harbor-row-button',
            can_focus: true,
            x_expand: true,
        });
        this._button.connect('clicked', () => handlers.activate(this._port));
        this.add_child(this._button);

        const line = new St.BoxLayout({style_class: 'harbor-row-line', x_expand: true});
        this._number = monospace({
            style_class: 'harbor-port', text: `:${port.port}`, ...CENTRED,
        });
        line.add_child(this._number);
        line.add_child(this._createNames());
        this._actions = new RowActions(directory, port, {
            focusRow: () => this._button.grab_key_focus(),
            ask: () => handlers.ask(this._port),
            stop: force => handlers.stop([this._port], force),
            openInBrowser: () => handlers.openInBrowser(this._port),
        });
        line.add_child(this._actions);
        this._button.set_child(line);
    }

    _createNames() {
        const names = column({reactive: true, x_expand: true, ...CENTRED});
        this._name = new St.Label({style_class: 'harbor-name', ...CENTRED});
        this._pathShown = this._port.path !== '';
        this._path = new St.Label({
            style_class: 'harbor-path', visible: this._pathShown, clip_to_allocation: true,
        });
        if (this._port.own) {
            names.add_child(this._name);
        } else {
            const tag = new St.Label({style_class: 'harbor-tag', text: 'sys'});
            const title = new TaggedName(this._name, tag);
            names.connect('notify::hover', () => {
                title.expanded = names.hover;
            });
            names.add_child(title);
        }
        names.add_child(this._path);
        showFullTextOnHover(names, [this._name, this._path]);
        return names;
    }

    update(port, {status, open, selection, usage}) {
        this._port = port;
        this._usage = usage;
        const name = port.name || 'Unknown';
        setText(this._name, name);
        this._button.accessible_name = `${name}, port ${port.port}`;
        setText(this._path, Format.path(port.path, GLib.get_home_dir()));

        this._actions.setStatus(status);
        this.opacity = status === Status.STOPPING ? DIMMED : OPAQUE;
        setStyleClass(this, 'harbor-asking', status === Status.ASKING);
        setStyleClass(this, 'harbor-running', status === Status.RUNNING);
        for (const place of ['only', 'first', 'middle', 'last'])
            setStyleClass(this, `harbor-selected-${place}`, selection === place);
        this._setOpen(open);
        this._showPath(port.path !== '' && !open);
    }

    refresh(usage) {
        this._usage = usage;
        this._actions.setUsage(usage);
        this._details?.update(this._port, usage);
        this._showEnergy(Format.energy(usage.cpu).toLowerCase());
    }

    _showEnergy(energy) {
        if (energy === this._energy)
            return;
        setStyleClass(this._number, `harbor-${this._energy}`, false);
        setStyleClass(this._number, `harbor-${energy}`, true);
        this._energy = energy;
    }

    isOnLine(actor) {
        return this._button.contains(actor);
    }

    get lineHeight() {
        return naturalHeight(this._button);
    }

    get detailsHeight() {
        return this._detailsHeight;
    }

    _setOpen(open) {
        if (open === this._open)
            return;
        this._open = open;
        if (!this._details) {
            this._details = new Details(this._directory);
            this.add_child(this._details);
            this._details.update(this._port, this._usage);
            this._detailsHeight = naturalHeight(this._details);
            this._details.visible = false;
        }
        setStyleClass(this, 'harbor-moving', true);
        setStyleClass(this, 'harbor-opened', open);
        reveal(this._details, open, {onDone: () => this._onMoved()});
    }

    _onMoved() {
        setStyleClass(this, 'harbor-moving', false);
        if (!this._open) {
            this._details.destroy();
            this._details = null;
        }
    }

    _showPath(shown) {
        if (shown === this._pathShown)
            return;
        this._pathShown = shown;
        reveal(this._path, shown, {opacity: shown ? OPAQUE : 0});
    }
});
