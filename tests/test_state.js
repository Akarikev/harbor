import {State, Status, View} from '../extension/state.js';

const port = (number, extra = {}) => ({
    port: number, process: `${number}/1`, id: `${number}/${number}/1/me`,
    own: true, stoppable: true, ...extra,
});
const reply = ports => ({ports, usage: ports.map(() => ({cpu: 0, memory: 1}))});

function equal(actual, expected) {
    const [left, right] = [JSON.stringify(actual), JSON.stringify(expected)];
    if (left !== right)
        throw new Error(`expected ${right}, got ${left}`);
}

const system = port(22, {own: false, stoppable: false});
const [a, b, c] = [port(1), port(2), port(3)];
const all = [a, b, system, c];
const fresh = (showSystem = false) => {
    const state = new State(showSystem);
    state.setPorts(reply(all));
    return state;
};

const tests = {
    'views follow the replies'() {
        const state = new State(false);
        equal(state.view, View.LOADING);
        const ports = reply(all);
        equal(state.setPorts(ports), true);
        equal(state.setPorts(ports), false);
        equal(state.view, View.LIST);
        state.setUnreadable();
        equal(state.view, View.UNREADABLE);
        equal(state.setPorts(ports), true);
        equal(state.view, View.LIST);
        state.setMissing();
        equal(state.view, View.MISSING);
        state.setPorts(reply([system]));
        equal(state.view, View.EMPTY);
        state.showSystem = true;
        equal(state.view, View.LIST);
    },
    'the last CPU value stays until a new one arrives'() {
        const state = new State(false);
        const cpus = [-1, 12, -1, 30].map(cpu => {
            state.setPorts({ports: [a], usage: [{cpu, memory: 1}]});
            return state.usageOf(a).cpu;
        });
        equal(cpus, [-1, 12, 12, 30]);
        state.setPorts({ports: [port(1, {id: 'restarted'})], usage: [{cpu: -1, memory: 1}]});
        equal(state.usageOf({id: 'restarted'}).cpu, -1);
    },
    'reopening shows the last CPU value first'() {
        const state = new State(false);
        const read = cpu => {
            state.setPorts({ports: [a], usage: [{cpu, memory: 1}]});
            return state.usageOf(a).cpu;
        };
        equal(read(20), 20);
        state.close();
        equal([read(5), read(5)], [20, 5]);
    },
    'CPU does not flip between two numbers'() {
        const state = new State(false);
        const cpus = [2.4, 2.6, 2.4, 2.8, 2.5, 2.2, 0.1].map(cpu => {
            state.setPorts({ports: [a], usage: [{cpu, memory: 1}]});
            return state.usageOf(a).cpu;
        });
        equal(cpus, [2, 2, 2, 3, 3, 2, 0]);
    },
    'a range skips what cannot be stopped'() {
        const state = fresh(true);
        state.toggleSelected(a);
        state.selectTo(c);
        equal(state.selectedPorts, [a, b, c]);
        state.toggleSelected(b);
        equal(state.selectedPorts, [a, c]);
        state.toggleSelected(system);
        equal(state.selectedPorts, [a, c]);
    },
    'a range keeps earlier picks'() {
        const state = fresh();
        const [d, e] = [port(4), port(5)];
        state.setPorts(reply([a, b, c, d, e]));
        state.toggleSelected(a);
        state.toggleSelected(c);
        state.selectTo(e);
        equal(state.selectedPorts, [a, c, d, e]);
    },
    'selecting closes the open row and includes it'() {
        const state = fresh();
        state.toggleOpen(a);
        state.selectTo(b);
        equal(state.isOpen(a), false);
        equal(state.selectedPorts, [a, b]);
    },
    'dismiss clears choices once'() {
        const state = fresh();
        state.ask(a);
        equal(state.statusOf(a), Status.ASKING);
        equal(state.dismiss(), true);
        equal(state.dismiss(), false);
        equal(state.statusOf(a), Status.IDLE);
    },
    'a click on the row answers its question first'() {
        const state = fresh();
        state.ask(a);
        state.toggleOpen(a);
        equal(state.statusOf(a), Status.IDLE);
        equal(state.isOpen(a), false);
        state.toggleOpen(a);
        equal(state.isOpen(a), true);
    },
    'leaving a question keeps the selection'() {
        const state = fresh();
        state.toggleSelected(b);
        state.ask(a);
        state.leaveQuestion();
        equal(state.statusOf(a), Status.IDLE);
        equal(state.selectedPorts, [b]);
    },
    'stop outcomes'() {
        const state = fresh();
        state.beginStop([a, b, c]);
        equal(state.statusOf(a), Status.STOPPING);
        state.finishStop([a, b, c], new Map([[a.process, 'stopped'], [b.process, 'running']]));
        equal(state.visiblePorts, [b, c]);
        equal(state.statusOf(b), Status.RUNNING);
        equal(state.statusOf(c), Status.FAILED);
        state.close();
        equal(state.statusOf(b), Status.RUNNING);
        equal(state.statusOf(c), Status.IDLE);
    },
    'ports that go take their state with them'() {
        const state = fresh();
        state.toggleOpen(b);
        state.toggleSelected(b);
        state.setPorts(reply([a]));
        state.setPorts(reply(all));
        equal(state.isOpen(b), false);
        equal(state.selectedPorts, []);
    },
};

for (const [name, test] of Object.entries(tests)) {
    try {
        test();
    } catch (error) {
        throw new Error(`${name}: ${error.message}`);
    }
}
print(`${Object.keys(tests).length} state tests pass`);
