import GLib from 'gi://GLib';

export class Timeout {
    constructor() {
        this._source = 0;
    }

    start(milliseconds, task) {
        this.cancel();
        this._source = GLib.timeout_add(GLib.PRIORITY_DEFAULT, milliseconds, () => {
            this._source = 0;
            task();
            return GLib.SOURCE_REMOVE;
        });
    }

    cancel() {
        if (this._source)
            GLib.source_remove(this._source);
        this._source = 0;
    }
}
