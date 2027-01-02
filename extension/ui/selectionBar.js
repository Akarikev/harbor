import GObject from 'gi://GObject';
import St from 'gi://St';

import {CENTRED, forceStopPill, setText, stopPill} from './widgets.js';

export const SelectionBar = GObject.registerClass(
class HarborSelectionBar extends St.BoxLayout {
    _init(onStop) {
        super._init({style_class: 'harbor-bar', x_expand: true});
        this._count = new St.Label({style_class: 'harbor-count', x_expand: true, ...CENTRED});
        this.add_child(this._count);
        this.add_child(stopPill(() => onStop(false)));
        this.add_child(forceStopPill(() => onStop(true)));
    }

    setCount(count) {
        this.visible = count > 0;
        setText(this._count, `${count} selected`);
    }
});
