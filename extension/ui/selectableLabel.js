import Clutter from 'gi://Clutter';
import GObject from 'gi://GObject';
import St from 'gi://St';

import {copy} from './desktop.js';

export const SelectableLabel = GObject.registerClass(
class HarborSelectableLabel extends St.Label {
    _init(params) {
        super._init({can_focus: true, reactive: true, ...params});
        this.clutter_text.set({selectable: true, reactive: true});
        this.clutter_text.connect('key-press-event', (_text, event) => this._onKeyPress(event));
        this.clutter_text.connect('key-focus-out', () => this._clearSelection());
        this.connect('style-changed', () => this._applySelectionColors());
        this.connect('key-focus-in', () => {
            this.clutter_text.grab_key_focus();
            this.clutter_text.set_selection(0, -1);
        });
    }

    _applySelectionColors() {
        const theme = this.get_theme_node();
        this.clutter_text.set({
            selected_text_color: theme.get_color('selected-color'),
            selection_color: theme.get_color('selection-background-color'),
        });
    }

    _onKeyPress(event) {
        const selection = this.clutter_text.get_selection();
        const control = event.get_state() & Clutter.ModifierType.CONTROL_MASK;
        const isCopy = control && [Clutter.KEY_c, Clutter.KEY_C].includes(event.get_key_symbol());
        if (!isCopy || !selection)
            return Clutter.EVENT_PROPAGATE;
        copy(selection);
        return Clutter.EVENT_STOP;
    }

    _clearSelection() {
        const position = this.clutter_text.cursor_position;
        this.clutter_text.set_selection(position, position);
    }
});
