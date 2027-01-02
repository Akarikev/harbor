import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GObject from 'gi://GObject';
import St from 'gi://St';

import {Spinner} from 'resource:///org/gnome/shell/ui/animation.js';

import {Poller} from '../poller.js';
import {Service, isCancelled, isMissing, isScanFailure} from '../service.js';
import {State, View} from '../state.js';
import {openUri} from './desktop.js';
import {Footer} from './footer.js';
import {Header} from './header.js';
import {Missing} from './missing.js';
import {PortList} from './portList.js';
import {SelectionBar} from './selectionBar.js';
import {makeVertical, setText} from './widgets.js';

const REFRESH_INTERVAL = 2000;
const MESSAGES = {
    [View.EMPTY]: 'No ports open',
    [View.UNREADABLE]: "Couldn't read ports",
};

export const Popup = GObject.registerClass(
class HarborPopup extends St.BoxLayout {
    _init(directory, settings, closeMenu, quit) {
        super._init({style_class: 'harbor-popup', x_expand: true, reactive: true});
        makeVertical(this);
        this._closeMenu = closeMenu;
        this._service = new Service();
        this._state = new State(settings.get_boolean('show-system'));
        this._poller = new Poller(REFRESH_INTERVAL, cancellable => this._refresh(cancellable));
        this._kills = new Gio.Cancellable();

        this._createChildren(directory, settings, quit);
        settings.connectObject('changed::show-system', () => {
            this._state.showSystem = settings.get_boolean('show-system');
            this._render();
        }, this);
        this.connect('captured-event', (_popup, event) => this._leaveQuestion(event));
        this.connect('destroy', () => {
            settings.disconnectObject(this);
            this._poller.stop();
            this._kills.cancel();
        });
        this._render();
    }

    _createChildren(directory, settings, quit) {
        this._header = new Header(directory, settings);
        this._spinner = new Spinner(16);
        this._loading = new St.Bin({style_class: 'harbor-message', child: this._spinner});
        this._message = new St.Label({
            style_class: 'harbor-message',
            x_align: Clutter.ActorAlign.CENTER,
        });
        this._list = new PortList(directory, {
            activate: port => this._activate(port),
            ask: port => this._change(() => this._state.ask(port)),
            stop: (ports, force) => this._stop(ports, force),
            openInBrowser: port => {
                openUri(`http://localhost:${port.port}`);
                this._closeMenu();
            },
        });
        this._bar = new SelectionBar(force => this._stop(this._state.selectedPorts, force));
        this._missing = new Missing(this._closeMenu);
        this._footer = new Footer(quit);
        for (const child of [
            this._header, this._loading, this._message, this._list, this._bar, this._missing,
            this._footer,
        ])
            this.add_child(child);
    }

    get handle() {
        return this._header;
    }

    start() {
        this._poller.start();
    }

    stop() {
        this._poller.stop();
        this._change(() => this._state.close());
    }

    dismiss() {
        const dismissed = this._state.dismiss();
        if (dismissed)
            this._render();
        return dismissed;
    }

    _leaveQuestion(event) {
        const {asking} = this._state;
        const isPress = event.type() === Clutter.EventType.BUTTON_PRESS ||
            event.type() === Clutter.EventType.TOUCH_BEGIN;
        if (asking !== null && isPress &&
            !this._list.isOnLine(asking, global.stage.get_event_actor(event)))
            this._change(() => this._state.leaveQuestion());
        return Clutter.EVENT_PROPAGATE;
    }

    _change(action) {
        action();
        this._render();
    }

    _render() {
        const {view} = this._state;
        this._header.visible = view !== View.MISSING;
        this._loading.visible = view === View.LOADING;
        this._message.visible = view in MESSAGES;
        this._list.visible = view === View.LIST;
        this._missing.visible = view === View.MISSING;

        this._header.setCount(this._state.visiblePorts.length);
        this._bar.setCount(view === View.LIST ? this._state.selectedPorts.length : 0);
        this._footer.visible = !this._bar.visible;
        setText(this._message, MESSAGES[view] ?? '');
        if (view === View.LOADING)
            this._spinner.play();
        else
            this._spinner.stop();
        this._list.update(this._state);
    }

    async _refresh(cancellable) {
        let reply;
        try {
            reply = await this._service.list(cancellable);
        } catch (error) {
            this._onListError(error);
            return;
        }
        if (cancellable.is_cancelled())
            return;
        if (this._state.setPorts(reply))
            this._render();
        else
            this._list.refresh(this._state);
    }

    _onListError(error) {
        if (isCancelled(error))
            return;
        if (isMissing(error))
            this._change(() => this._state.setMissing());
        else if (isScanFailure(error) || this._state.view === View.LOADING)
            this._change(() => this._state.setUnreadable());
    }

    _activate(port) {
        const [, , modifiers] = global.get_pointer();
        this._change(() => {
            if (modifiers & Clutter.ModifierType.SHIFT_MASK)
                this._state.selectTo(port);
            else if (modifiers & Clutter.ModifierType.CONTROL_MASK)
                this._state.toggleSelected(port);
            else
                this._state.toggleOpen(port);
        });
    }

    async _stop(ports, force) {
        this._change(() => this._state.beginStop(ports));
        let outcomes = new Map();
        try {
            outcomes = await this._service.kill(ports, force, this._kills);
        } catch (error) {
            if (isCancelled(error))
                return;
            logError(error, 'Could not stop processes');
        }
        this._change(() => this._state.finishStop(ports, outcomes));
    }
});
