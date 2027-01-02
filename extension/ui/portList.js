import GObject from 'gi://GObject';
import St from 'gi://St';

import {ensureActorVisibleInScrollView} from 'resource:///org/gnome/shell/misc/animationUtils.js';

import {MOTION} from './reveal.js';
import {Row} from './row.js';
import {column} from './widgets.js';

export const PortList = GObject.registerClass(
class HarborPortList extends St.ScrollView {
    _init(directory, handlers) {
        super._init({
            style_class: 'harbor-list',
            hscrollbar_policy: St.PolicyType.NEVER,
            overlay_scrollbars: true,
            x_expand: true,
        });
        this._directory = directory;
        this._handlers = handlers;
        this._rows = new Map();
        this._opened = null;
        this._box = column({x_expand: true});
        this.child = this._box;

        global.stage.connectObject('notify::key-focus', () => this._scrollToFocus(), this);
        this.connect('destroy', () => global.stage.disconnectObject(this));
    }

    vfunc_get_preferred_height(width) {
        return super.vfunc_get_preferred_height(width).map(Math.ceil);
    }

    update(state) {
        const ports = state.visiblePorts;
        this._removeMissing(ports);
        ports.forEach((port, index) => {
            this._rowFor(port, index).update(port, {
                status: state.statusOf(port),
                open: state.isOpen(port),
                selection: selectionPlace(state, ports, index),
                usage: state.usageOf(port),
            });
        });
        this.refresh(state);
        this._revealOpened(ports, ports.findIndex(port => state.isOpen(port)));
    }

    refresh(state) {
        for (const port of state.visiblePorts)
            this._rows.get(port.id).refresh(state.usageOf(port));
    }

    isOnLine(id, actor) {
        return this._rows.get(id)?.isOnLine(actor) ?? false;
    }

    _rowFor(port, index) {
        let row = this._rows.get(port.id);
        if (!row) {
            row = new Row(this._directory, port, this._handlers);
            this._rows.set(port.id, row);
            this._box.insert_child_at_index(row, index);
        }
        return row;
    }

    _removeMissing(ports) {
        const ids = new Set(ports.map(port => port.id));
        for (const [id, row] of this._rows) {
            if (!ids.has(id)) {
                row.destroy();
                this._rows.delete(id);
            }
        }
    }

    _revealOpened(ports, index) {
        const opened = ports[index]?.id ?? null;
        if (opened && opened !== this._opened)
            this._scrollTo(ports.map(port => this._rows.get(port.id)), index);
        this._opened = opened;
    }

    _scrollTo(rows, index) {
        const lines = rows.map(row => row.lineHeight);
        const sum = heights => heights.reduce((total, height) => total + height, 0);
        const {detailsHeight} = rows[index];
        const top = sum(lines.slice(0, index));
        const bottom = top + lines[index] + detailsHeight;
        const page = Math.min(sum(lines) + detailsHeight, this.get_theme_node().get_max_height());
        const {vadjustment} = this;
        const target = Math.min(top, Math.max(vadjustment.value, bottom - page));
        vadjustment.ease(target, {
            ...MOTION,
            onComplete: () => {
                this.get_allocation_box();
                vadjustment.value = target;
            },
        });
    }

    _scrollToFocus() {
        const focus = global.stage.get_key_focus();
        if (focus && this._box.contains(focus))
            ensureActorVisibleInScrollView(this, focus);
    }
});

function selectionPlace(state, ports, index) {
    const selected = position => position in ports && state.isSelected(ports[position]);
    if (!selected(index))
        return null;
    const above = selected(index - 1);
    const below = selected(index + 1);
    if (above && below)
        return 'middle';
    if (above)
        return 'last';
    return below ? 'first' : 'only';
}
