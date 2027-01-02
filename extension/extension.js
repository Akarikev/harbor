import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {Indicator} from './indicator.js';
import {Launcher} from './launcher.js';

export default class HarborExtension extends Extension {
    enable() {
        this._launcher = new Launcher(() => this._open());
        if (!this._hasQuit)
            this._addIndicator();
    }

    disable() {
        this._launcher.destroy();
        this._launcher = null;
        this._hasQuit &&= Main.sessionMode.isLocked;
        this._removeIndicator();
    }

    _open() {
        if (this._hasQuit) {
            this._hasQuit = false;
            this._addIndicator();
        }
        this._indicator.open();
    }

    _quit() {
        this._hasQuit = true;
        this._removeIndicator();
    }

    _addIndicator() {
        this._indicator = new Indicator(this.dir, this.getSettings(), () => this._quit());
        Main.panel.addToStatusArea(this.uuid, this._indicator);
    }

    _removeIndicator() {
        this._indicator?.destroy();
        this._indicator = null;
    }
}
