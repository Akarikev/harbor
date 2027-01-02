export const PORTS = [
  { port: 631, name: "cupsd", owner: "root", cpu: [0], memory: "12 MB", pid: 1184, running: "3d", command: "/usr/sbin/cupsd -l" },
  { port: 2375, name: "dockerd", owner: "root", cpu: [1, 2, 1], memory: "88 MB", pid: 1302, running: "3d", command: "/usr/bin/dockerd -H fd:// -H tcp://127.0.0.1:2375" },
  { port: 3000, name: "next dev", path: "~/code/shop", cpu: [3], memory: "184 MB", pid: 48213, running: "2h 14m", command: "node ~/code/shop/node_modules/.bin/next dev" },
  { port: 3001, name: "bun dev", path: "~/code/chat", cpu: [1], memory: "62 MB", pid: 48977, running: "1h 52m", command: "bun run dev" },
  { port: 5173, name: "vite", path: "~/code/docs", cpu: [12, 14, 27, 33, 22, 9, 3, 2, 6], memory: "96 MB", pid: 50127, running: "41m", command: "node ~/code/docs/node_modules/.bin/vite" },
  { port: 5432, name: "postgres", owner: "postgres", cpu: [0], memory: "34 MB", pid: 1420, running: "3d", command: "/usr/lib/postgresql/17/bin/postgres" },
  { port: 8000, name: "fastapi", path: "~/code/api", cpu: [2], memory: "71 MB", pid: 51904, running: "26m", command: "python3 ~/code/api/.venv/bin/fastapi dev main.py" },
  { port: 8888, name: "jupyter-lab", path: "~/code/notes", cpu: [41], memory: "310 MB", pid: 39450, running: "5h 3m", command: "python3 ~/.local/bin/jupyter-lab --no-browser", ignoresStop: true },
];
