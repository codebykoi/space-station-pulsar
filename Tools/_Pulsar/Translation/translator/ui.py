"""Terminal UI helpers with `rich` support (progress bars, colored diffs, BBCode-safe panels)
and clean ANSI fallback when `rich` is not installed.
"""

from __future__ import annotations

import os
import sys
from contextlib import contextmanager
from typing import Iterable, Iterator, Sequence

try:
    from rich.console import Console
    from rich.panel import Panel
    from rich.progress import (
        BarColumn,
        MofNCompleteColumn,
        Progress,
        SpinnerColumn,
        TextColumn,
        TimeElapsedColumn,
        TimeRemainingColumn,
    )
    from rich.syntax import Syntax
    from rich.table import Table
    from rich.text import Text

    _HAS_RICH = True
    _CONSOLE = Console()
except ImportError:
    _HAS_RICH = False
    _CONSOLE = None


def _enable_windows_ansi() -> bool:
    if os.name != "nt":
        return sys.stdout.isatty()
    try:
        import ctypes

        kernel32 = ctypes.windll.kernel32  # type: ignore[attr-defined]
        handle = kernel32.GetStdHandle(-11)  # STD_OUTPUT_HANDLE
        mode = ctypes.c_uint32()
        if kernel32.GetConsoleMode(handle, ctypes.byref(mode)):
            kernel32.SetConsoleMode(handle, mode.value | 0x0004)
            return True
    except Exception:
        pass
    return False


_ANSI_OK = _enable_windows_ansi()

C_RESET = "\033[0m" if _ANSI_OK else ""
C_BOLD = "\033[1m" if _ANSI_OK else ""
C_DIM = "\033[2m" if _ANSI_OK else ""
C_RED = "\033[31m" if _ANSI_OK else ""
C_GREEN = "\033[32m" if _ANSI_OK else ""
C_YELLOW = "\033[33m" if _ANSI_OK else ""
C_BLUE = "\033[34m" if _ANSI_OK else ""
C_CYAN = "\033[36m" if _ANSI_OK else ""
C_MAGENTA = "\033[35m" if _ANSI_OK else ""


def has_rich() -> bool:
    return _HAS_RICH


def info(msg: str) -> None:
    if _HAS_RICH and _CONSOLE is not None:
        _CONSOLE.print(msg, style="cyan", markup=False)
    else:
        print(f"{C_CYAN}{msg}{C_RESET}")


def success(msg: str) -> None:
    if _HAS_RICH and _CONSOLE is not None:
        _CONSOLE.print(msg, style="green", markup=False)
    else:
        print(f"{C_GREEN}{msg}{C_RESET}")


def warn(msg: str) -> None:
    if _HAS_RICH and _CONSOLE is not None:
        _CONSOLE.print(msg, style="yellow", markup=False)
    else:
        print(f"{C_YELLOW}{msg}{C_RESET}")


def error(msg: str) -> None:
    if _HAS_RICH and _CONSOLE is not None:
        _CONSOLE.print(msg, style="bold red", markup=False)
    else:
        print(f"{C_BOLD}{C_RED}{msg}{C_RESET}", file=sys.stderr)


def dim(msg: str) -> None:
    if _HAS_RICH and _CONSOLE is not None:
        _CONSOLE.print(msg, style="dim", markup=False)
    else:
        print(f"{C_DIM}{msg}{C_RESET}")


def print_panel(title: str, body: str, border_style: str = "cyan") -> None:
    """Render a panel safely without parsing SS14 BBCode tags (like `[color=red]`) as Rich markup."""
    if _HAS_RICH and _CONSOLE is not None:
        _CONSOLE.print(
            Panel(
                Text(body),
                title=Text(title, style="bold"),
                border_style=border_style,
                expand=True,
            )
        )
        return
    width = 78
    bar = "=" * width
    print(f"\n{C_BOLD}{C_CYAN}{bar}{C_RESET}")
    print(f"{C_BOLD}{title}{C_RESET}")
    print(f"{C_DIM}{'-' * width}{C_RESET}")
    print(body)
    print(f"{C_CYAN}{bar}{C_RESET}")


def print_table(title: str, columns: Sequence[str], rows: Iterable[Sequence[str]]) -> None:
    rows_list = [list(r) for r in rows]
    if _HAS_RICH and _CONSOLE is not None:
        table = Table(title=Text(title, style="bold"), show_lines=False)
        for col in columns:
            table.add_column(str(col))
        for row in rows_list:
            table.add_row(*[Text(str(c)) for c in row])
        _CONSOLE.print(table)
        return

    widths = [len(c) for c in columns]
    for row in rows_list:
        for i, cell in enumerate(row):
            if i < len(widths):
                widths[i] = max(widths[i], len(str(cell)))

    print(f"\n{C_BOLD}{title}{C_RESET}")
    header = "  ".join(str(c).ljust(widths[i]) for i, c in enumerate(columns))
    print(f"{C_BOLD}{header}{C_RESET}")
    print("  ".join("-" * w for w in widths))
    for row in rows_list:
        line = "  ".join(str(row[i] if i < len(row) else "").ljust(widths[i]) for i in range(len(columns)))
        print(line)


def print_diff(diff_text: str) -> None:
    """Print unified diff with syntax highlighting (Rich) or ANSI color fallback."""
    if not diff_text:
        return
    if _HAS_RICH and _CONSOLE is not None:
        _CONSOLE.print(Syntax(diff_text, "diff", theme="monokai", word_wrap=True))
        return
    for line in diff_text.splitlines():
        if line.startswith("+++") or line.startswith("---"):
            print(f"{C_BOLD}{line}{C_RESET}")
        elif line.startswith("@@"):
            print(f"{C_CYAN}{line}{C_RESET}")
        elif line.startswith("+"):
            print(f"{C_GREEN}{line}{C_RESET}")
        elif line.startswith("-"):
            print(f"{C_RED}{line}{C_RESET}")
        else:
            print(line)


class _SimpleProgressHandle:
    def __init__(self, total: int, description: str) -> None:
        self.total = total
        self.current = 0
        self.description = description

    def advance(self, step: int = 1, status: str | None = None) -> None:
        self.current += step
        if status:
            info(f"[{self.current}/{self.total}] {status}")

    def update(self, status: str) -> None:
        info(f"[{self.current}/{self.total}] {status}")


class _RichProgressHandle:
    def __init__(self, progress: "Progress", task_id: int) -> None:
        self._progress = progress
        self._task_id = task_id

    def advance(self, step: int = 1, status: str | None = None) -> None:
        if status is not None:
            self._progress.update(self._task_id, advance=step, description=status)
        else:
            self._progress.advance(self._task_id, step)

    def update(self, status: str) -> None:
        self._progress.update(self._task_id, description=status)


@contextmanager
def progress_bar(total: int, description: str = "Выполнение...") -> Iterator[_RichProgressHandle | _SimpleProgressHandle]:
    """Context manager yielding a progress handle with `.advance(step, status=...)`."""
    if _HAS_RICH and _CONSOLE is not None and sys.stdout.isatty():
        progress = Progress(
            SpinnerColumn(),
            TextColumn("[progress.description]{task.description}", markup=False),
            BarColumn(),
            MofNCompleteColumn(),
            TimeElapsedColumn(),
            TimeRemainingColumn(),
            console=_CONSOLE,
            transient=False,
        )
        with progress:
            task_id = progress.add_task(description, total=total)
            yield _RichProgressHandle(progress, task_id)
    else:
        yield _SimpleProgressHandle(total, description)
