Worldshaper @VERSION@ for Windows 10 and 11 (64-bit)

Start it: double-click Worldshaper.exe. It is one file and needs no installer; keep it anywhere.
Windows may say "Windows protected your PC" because the file is not signed: choose More info, then Run anyway.

This Windows version was built on a Mac and has not yet been run on a Windows PC. The Mac version is the main one.

Needs: a graphics card with a current driver (Vulkan or DirectX 12), 8 GB of memory.
If the window stays black or the game closes at once, start it from a terminal with another graphics backend:
    set WGPU_BACKEND=dx12
    Worldshaper.exe
(or WGPU_BACKEND=vulkan), and update the graphics driver.

Your worlds, creations, settings and screenshots are in  %APPDATA%\Worldshaper  (paste that into Explorer's address bar).
Deleted worlds go to the Recycle Bin. An AI key, if you enter one, is kept in Windows Credential Manager, not in a file.

Open a .world or .wscreation file by dragging it onto Worldshaper.exe, or with Import inside the game.
From a terminal:  Worldshaper.exe --help
