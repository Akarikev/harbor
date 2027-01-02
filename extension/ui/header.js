import Gio from 'gi://Gio';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import {showLabelOnHover} from './tooltip.js';
import {CENTRED, icon, iconButton, setText} from './widgets.js';

export const Header = GObject.registerClass(
class HarborHeader extends St.BoxLayout {
    _init(directory, settings) {
        super._init({style_class: 'harbor-header', x_expand: true, reactive: true});
        this._count = new St.Label({style_class: 'harbor-count', x_expand: true, ...CENTRED});
        this.add_child(new St.Label({style_class: 'harbor-heading', text: 'Harbor', ...CENTRED}));
        this.add_child(this._count);
        this.add_child(systemToggle(settings));
        this.add_child(pinButton(directory, settings));
    }

    setCount(count) {
        setText(this._count, `${count} open`);
    }
});

function pinButton(directory, settings) {
    const button = iconButton(directory, 'harbor-pinned', '', () => {
        settings.set_boolean('popped-out', !settings.get_boolean('popped-out'));
    });
    const update = () => {
        const pinned = !settings.get_boolean('popped-out');
        button.child = icon(
            directory, pinned ? 'harbor-pinned' : 'harbor-unpinned', {style_class: 'harbor-icon'});
        button.accessible_name = pinned ? 'Unpin from the top bar' : 'Pin to the top bar';
    };
    settings.connectObject('changed::popped-out', update, button);
    update();
    showLabelOnHover(button);
    return button;
}

function systemToggle(settings) {
    const toggle = new PopupMenu.Switch(settings.get_boolean('show-system'));
    toggle.reactive = false;
    settings.bind('show-system', toggle, 'state', Gio.SettingsBindFlags.GET);

    const line = new St.BoxLayout({style_class: 'harbor-system'});
    line.add_child(new St.Label({text: 'System', ...CENTRED}));
    line.add_child(toggle);

    const button = new St.Button({
        style_class: 'harbor-system-button',
        child: line,
        can_focus: true,
        toggle_mode: true,
        accessible_name: 'System ports',
        ...CENTRED,
    });
    settings.bind('show-system', button, 'checked', Gio.SettingsBindFlags.DEFAULT);
    return button;
}
