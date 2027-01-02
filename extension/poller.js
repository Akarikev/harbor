import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

export class Poller {
    constructor(interval, task) {
        this._interval = interval;
        this._task = task;
        this._timer = 0;
        this._running = null;
    }

    start() {
        if (this._timer)
            return;
        this._run();
        this._timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, this._interval, () => {
            this._run();
            return GLib.SOURCE_CONTINUE;
        });
    }

    stop() {
        if (this._timer)
            GLib.source_remove(this._timer);
        this._timer = 0;
        this._running?.cancel();
        this._running = null;
    }

    async _run() {
        if (this._running)
            return;
        const running = new Gio.Cancellable();
        this._running = running;
        try {
            await this._task(running);
        } finally {
            if (this._running === running)
                this._running = null;
        }
    }
}
