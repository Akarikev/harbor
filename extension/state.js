export const View = {
    LOADING: 'loading',
    LIST: 'list',
    EMPTY: 'empty',
    UNREADABLE: 'unreadable',
    MISSING: 'missing',
};

export const Status = {
    IDLE: 'idle',
    ASKING: 'asking',
    STOPPING: 'stopping',
    RUNNING: 'running',
    FAILED: 'failed',
};

const CPU_STEP = 0.75;

export class State {
    constructor(showSystem) {
        this.showSystem = showSystem;
        this._listed = null;
        this._ports = null;
        this._usage = new Map();
        this._problem = null;
        this._stops = new Map();
        this._selected = new Set();
        this._anchor = null;
        this._asking = null;
        this._opened = null;
        this._reopened = false;
    }

    get view() {
        if (this._problem)
            return this._problem;
        if (this._ports === null)
            return View.LOADING;
        return this.visiblePorts.length ? View.LIST : View.EMPTY;
    }

    get visiblePorts() {
        return (this._ports ?? []).filter(port => port.own || this.showSystem);
    }

    get selectedPorts() {
        return this.visiblePorts.filter(port => this._selected.has(port.id));
    }

    usageOf(port) {
        return this._usage.get(port.id);
    }

    isOpen(port) {
        return this._opened === port.id;
    }

    isSelected(port) {
        return this._selected.has(port.id);
    }

    statusOf(port) {
        const stop = this._stops.get(port.process);
        if (stop === Status.STOPPING || stop === Status.RUNNING)
            return stop;
        if (this._asking === port.id)
            return Status.ASKING;
        return stop ?? Status.IDLE;
    }

    setPorts({ports, usage}) {
        this._usage = new Map(ports.map(
            (port, index) => [port.id, this._steady(port, usage[index])]));
        this._reopened = false;
        const changed = ports !== this._listed || this._problem !== null;
        if (ports !== this._listed) {
            this._listed = ports;
            this._ports = ports;
            this._forgetGone();
        }
        this._problem = null;
        return changed;
    }

    _steady(port, {cpu, memory}) {
        const shown = this._usage.get(port.id)?.cpu ?? -1;
        const keep = cpu < 0 ||
            (shown >= 0 && (this._reopened || Math.abs(cpu - shown) < CPU_STEP));
        return {cpu: keep ? shown : Math.round(cpu), memory};
    }

    setMissing() {
        this._listed = null;
        this._ports = null;
        this._problem = View.MISSING;
    }

    setUnreadable() {
        this._problem = View.UNREADABLE;
    }

    toggleOpen(port) {
        const wasOpen = this.isOpen(port);
        const wasAsking = this._asking === port.id;
        this._clearChoices();
        if (wasAsking)
            return;
        this._anchor = port.id;
        this._opened = wasOpen ? null : port.id;
    }

    toggleSelected(port) {
        this._startSelecting();
        this._anchor = port.id;
        if (!this._selected.delete(port.id) && this._isSelectable(port))
            this._selected.add(port.id);
    }

    selectTo(port) {
        const ports = this.visiblePorts;
        const end = ports.indexOf(port);
        const anchor = ports.findIndex(other => other.id === this._anchor);
        const start = anchor < 0 ? end : anchor;
        const range = ports.slice(Math.min(start, end), Math.max(start, end) + 1);
        this._startSelecting();
        this._anchor = ports[start].id;
        for (const other of range) {
            if (this._isSelectable(other))
                this._selected.add(other.id);
        }
    }

    ask(port) {
        this._asking = port.id;
    }

    get asking() {
        return this._asking;
    }

    leaveQuestion() {
        this._asking = null;
    }

    dismiss() {
        if (this._asking === null && this._selected.size === 0)
            return false;
        this._clearChoices();
        return true;
    }

    close() {
        this._reopened = true;
        this._clearChoices();
        this._opened = null;
        for (const [process, stop] of this._stops) {
            if (stop === Status.FAILED)
                this._stops.delete(process);
        }
    }

    beginStop(ports) {
        for (const port of ports)
            this._stops.set(port.process, Status.STOPPING);
        this._clearChoices();
    }

    finishStop(ports, outcomes) {
        const ended = new Set();
        for (const {process} of ports) {
            switch (outcomes.get(process)) {
            case 'stopped':
            case 'gone':
                this._stops.delete(process);
                ended.add(process);
                break;
            case 'running':
                this._stops.set(process, Status.RUNNING);
                break;
            default:
                this._stops.set(process, Status.FAILED);
            }
        }
        this._ports = this._ports?.filter(port => !ended.has(port.process)) ?? null;
    }

    _startSelecting() {
        this._asking = null;
        this._opened = null;
    }

    _isSelectable(port) {
        return port.stoppable && this._stops.get(port.process) !== Status.STOPPING;
    }

    _clearChoices() {
        this._selected.clear();
        this._anchor = null;
        this._asking = null;
    }

    _forgetGone() {
        const ids = new Set(this._ports.map(port => port.id));
        const processes = new Set(this._ports.map(port => port.process));
        for (const id of this._selected) {
            if (!ids.has(id))
                this._selected.delete(id);
        }
        for (const [process, stop] of this._stops) {
            if (!processes.has(process) && stop !== Status.STOPPING)
                this._stops.delete(process);
        }
        this._anchor = ids.has(this._anchor) ? this._anchor : null;
        this._asking = ids.has(this._asking) ? this._asking : null;
        this._opened = ids.has(this._opened) ? this._opened : null;
    }
}
