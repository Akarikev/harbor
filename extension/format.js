export function cpu(percent) {
    return percent < 0 ? '' : `${Math.round(percent)}%`;
}

export function energy(percent) {
    if (percent < 0)
        return 'Measuring';
    if (percent < 5)
        return 'Low';
    return percent < 20 ? 'Medium' : 'High';
}

export function memory(bytes) {
    const megabytes = Math.round(bytes / 1e6);
    return megabytes < 1000 ? `${megabytes} MB` : `${(bytes / 1e9).toFixed(1)} GB`;
}

export function duration(seconds) {
    const minutes = Math.floor(seconds / 60);
    const hours = Math.floor(minutes / 60);
    if (minutes < 1)
        return `${seconds}s`;
    if (hours < 1)
        return `${minutes}m`;
    if (hours >= 24)
        return `${Math.floor(hours / 24)}d`;
    return minutes % 60 ? `${hours}h ${minutes % 60}m` : `${hours}h`;
}

export function age(started, now) {
    return duration(Math.max(0, Math.floor(now - started)));
}

export function address(addresses, port) {
    const hosts = addresses.map(host => {
        if (host === '::1' || host.startsWith('127.'))
            return 'localhost';
        return host.includes(':') ? `[${host}]` : host;
    });
    return [...new Set(hosts)].map(host => `${host}:${port}`).join(', ');
}

export function path(directory, home) {
    if (directory === home)
        return '~';
    return directory.startsWith(`${home}/`) ? `~${directory.slice(home.length)}` : directory;
}

export function command(text, home) {
    return text.split(' ').map(word => path(word, home)).join(' ');
}
