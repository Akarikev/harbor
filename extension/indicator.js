import Clutter from 'gi://Clutter';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import {Panel} from './ui/panel.js';
import {Popup} from './ui/popup.js';
import {Surface} from './ui/surface.js';
import {icon} from './ui/widgets.js';

class Menu extends PopupMenu.PopupMenu {
    constructor(sourceActor) {
        super(sourceActor, 0.5, St.Side.TOP);
        this.panel = null;
    }

    open(animate) {
        if (!this.panel)
            super.open(animate);
    }

    toggle() {
        if (this.panel)
            this.panel.toggle();
        else
            super.toggle();
    }
}

export const Indicator = GObject.registerClass(
class HarborIndicator extends PanelMenu.Button {
    _init(directory, settings, quit) {
        super._init(0.5, 'Harbor', true);
        this.add_child(icon(directory, 'harbor', {style_class: 'system-status-icon'}));

        this._settings = settings;
        this.setMenu(new Menu(this));
        this._popup = new Popup(directory, settings, () => this.menu.close(), quit);
        this._surface = new Surface(this._popup);
        this.menu.box.add_style_class_name('harbor-menu');
        // Harbor draws its own blur; this keeps Blur my Shell from blurring the menu a second time.
        this.menu.box.add_style_class_name('bms-popup-blur-skip');
        this.menu.connect('open-state-changed', (_menu, open) => {
            if (open)
                this._popup.start();
        });
        this.menu.connect('menu-closed', () => {
            if (!this.menu.panel)
                this._popup.stop();
        });
        this.menu.actor.connect('captured-event', (_actor, event) => this._onMenuEvent(event));

        settings.connectObject('changed::popped-out', () => this._move(), this);
        this.connect('destroy', () => {
            settings.disconnectObject(this);
            this.menu?.panel?.destroy();
        });
        if (settings.get_boolean('popped-out'))
            this._popOut();
        else
            this.menu.box.add_child(this._surface);
    }

    open() {
        (this.menu.panel ?? this.menu).open();
    }

    _move() {
        if (this._settings.get_boolean('popped-out')) {
            const [x, y] = this.menu.box.get_transformed_position();
            this.menu.close();
            this.menu.box.remove_child(this._surface);
            this._popOut();
            this.menu.panel.moveTo(x, y);
            this.menu.panel.open();
        } else {
            this.menu.panel.release();
            this.menu.panel = null;
            this.menu.box.add_child(this._surface);
            this.menu.open();
        }
    }

    _popOut() {
        this.menu.panel = new Panel(this._surface, this._popup, this._settings, this);
    }

    _onMenuEvent(event) {
        const escape = event.type() === Clutter.EventType.KEY_PRESS &&
            event.get_key_symbol() === Clutter.KEY_Escape;
        return escape && this._popup.dismiss() ? Clutter.EVENT_STOP : Clutter.EVENT_PROPAGATE;
    }
});
