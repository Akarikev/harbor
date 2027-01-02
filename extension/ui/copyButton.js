import Clutter from 'gi://Clutter';
import GObject from 'gi://GObject';
import St from 'gi://St';

import {Timeout} from '../timeout.js';
import {copy} from './desktop.js';
import {CENTRED, icon} from './widgets.js';

const CONFIRMATION = 1500;
const FADE = 120;

export const CopyButton = GObject.registerClass(
class HarborCopyButton extends St.Button {
    _init(directory, label, getText) {
        super._init({
            style_class: 'harbor-icon-button',
            accessible_name: label,
            can_focus: true,
            ...CENTRED,
        });
        this._directory = directory;
        this._timeout = new Timeout();
        this._show('harbor-copy');
        this.connect('clicked', () => {
            copy(getText());
            this._confirm();
        });
        this.connect('destroy', () => this._timeout.cancel());
    }

    _confirm() {
        this._show('harbor-check');
        this._timeout.start(CONFIRMATION, () => this._show('harbor-copy'));
    }

    _show(name) {
        this.child = icon(this._directory, name, {style_class: 'harbor-icon', opacity: 0});
        this.child.set_pivot_point(0.5, 0.5);
        this.child.set_scale(0.6, 0.6);
        this.child.ease({
            opacity: 255,
            scale_x: 1,
            scale_y: 1,
            duration: FADE,
            mode: Clutter.AnimationMode.EASE_OUT_QUAD,
        });
    }
});
