import Clutter from 'gi://Clutter';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {Timeout} from '../timeout.js';

const DELAY = 300;
const FADE = 100;
const GAP = 4;

export function showFullTextOnHover(widget, labels) {
    addTooltip(widget, () => {
        const cut = labels.filter(isCut);
        return {target: cut[0], text: cut.map(label => label.text).join('\n')};
    });
}

export function showLabelOnHover(button) {
    addTooltip(button, () => ({target: button, text: button.accessible_name}));
}

function addTooltip(widget, describe) {
    const tooltip = new Tooltip(widget, describe);
    widget.track_hover = true;
    widget.connect('notify::hover', () => {
        if (widget.hover)
            tooltip.schedule();
        else
            tooltip.hide();
    });
    widget.connect('notify::mapped', () => tooltip.hide());
    widget.connect('destroy', () => tooltip.hide());
}

class Tooltip {
    constructor(widget, describe) {
        this._widget = widget;
        this._describe = describe;
        this._timeout = new Timeout();
        this._label = null;
    }

    schedule() {
        this.hide();
        this._timeout.start(DELAY, () => this._show());
    }

    hide() {
        this._timeout.cancel();
        this._label?.destroy();
        this._label = null;
    }

    _show() {
        const {target, text} = this._describe();
        if (!text)
            return;
        this._label = new St.Label({style_class: 'harbor-tooltip', text, opacity: 0});
        this._label.clutter_text.line_wrap = true;
        Main.uiGroup.add_child(this._label);
        this._place(target);
        this._label.ease({
            opacity: 255, duration: FADE, mode: Clutter.AnimationMode.EASE_OUT_QUAD,
        });
    }

    _place(target) {
        const monitor = Main.layoutManager.findMonitorForActor(this._widget);
        const [, , width, height] = this._label.get_preferred_size();
        const [x] = target.get_transformed_position();
        const [, top] = this._widget.get_transformed_position();
        const [, widgetHeight] = this._widget.get_transformed_size();
        const below = top + widgetHeight + GAP;
        const fits = below + height <= monitor.y + monitor.height;
        const right = monitor.x + monitor.width - width - GAP;
        this._label.set({
            translation_x: Math.round(Math.min(x, right)),
            translation_y: Math.round(fits ? below : top - height - GAP),
        });
    }
}

function isCut(label) {
    return label.mapped && label.clutter_text.get_layout().is_ellipsized();
}
