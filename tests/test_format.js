import * as Format from '../extension/format.js';

const cases = [
    [Format.cpu(-1), ''], [Format.cpu(0), '0%'], [Format.cpu(0.4), '0%'], [Format.cpu(1.5), '2%'],
    [Format.cpu(9.96), '10%'], [Format.cpu(98.4), '98%'],
    [Format.energy(-1), 'Measuring'], [Format.energy(4), 'Low'], [Format.energy(5), 'Medium'],
    [Format.energy(19), 'Medium'], [Format.energy(20), 'High'],
    [Format.memory(184e6), '184 MB'], [Format.memory(999.6e6), '1.0 GB'],
    [Format.duration(45), '45s'], [Format.duration(35 * 60), '35m'], [Format.duration(7200), '2h'],
    [Format.duration(8040), '2h 14m'], [Format.duration(3 * 86400 + 5), '3d'],
    [Format.age(100, 145.9), '45s'], [Format.age(100, 99), '0s'],
    [Format.address(['127.0.0.1', '::1'], 80), 'localhost:80'],
    [Format.address(['0.0.0.0', '::'], 80), '0.0.0.0:80, [::]:80'],
    [Format.path('/home/me', '/home/me'), '~'], [Format.path('/home/me/a', '/home/me'), '~/a'],
    [Format.path('/home/mel', '/home/me'), '/home/mel'],
    [Format.command('node /home/me/a', '/home/me'), 'node ~/a'],
];
for (const [actual, expected] of cases) {
    if (actual !== expected)
        throw new Error(`expected ${expected}, got ${actual}`);
}
print(`${cases.length} format cases pass`);
