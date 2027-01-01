import Clutter from 'gi://Clutter';
import GObject from 'gi://GObject';
import Pango from 'gi://Pango';
import St from 'gi://St';

import {CopyButton} from './copyButton.js';
import {monospace, setText} from './widgets.js';

export const CommandBox = GObject.registerClass(
class HarborCommandBox extends St.BoxLayout {
    _init(directory, copyLabel) {
        super._init({style_class: 'harbor-command', x_expand: true});
        this._command = '';
        this._label = monospace({style_class: 'harbor-command-text'});
        this._label.clutter_text.ellipsize = Pango.EllipsizeMode.NONE;

        const line = new St.BoxLayout();
        line.add_child(this._label);
        this._scroll = new St.ScrollView({
            style_class: 'harbor-command-scroll',
            hscrollbar_policy: St.PolicyType.EXTERNAL,
            vscrollbar_policy: St.PolicyType.NEVER,
            x_expand: true,
            child: line,
        });
        this._scroll.connect('scroll-event', (_scroll, event) => this._onScroll(event));
        this.add_child(this._scroll);
        this.add_child(new CopyButton(directory, copyLabel, () => this._command));
    }

    setCommand(command, shownAs = command) {
        this._command = command;
        setText(this._label, shownAs);
    }

    _onScroll(event) {
        if (!(event.get_flags() & Clutter.EventFlags.FLAG_POINTER_EMULATED)) {
            const {hadjustment} = this._scroll;
            hadjustment.value += scrollSteps(event) * hadjustment.step_increment;
        }
        return Clutter.EVENT_STOP;
    }
});

function scrollSteps(event) {
    switch (event.get_scroll_direction()) {
    case Clutter.ScrollDirection.UP:
    case Clutter.ScrollDirection.LEFT:
        return -1;
    case Clutter.ScrollDirection.DOWN:
    case Clutter.ScrollDirection.RIGHT:
        return 1;
    default: {
        const [horizontal, vertical] = event.get_scroll_delta();
        return Math.abs(horizontal) > Math.abs(vertical) ? horizontal : vertical;
    }
    }
}
