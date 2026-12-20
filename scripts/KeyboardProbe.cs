using System;
using System.Runtime.InteropServices;

// Loaded only by the installed-app keyboard test on a disposable Windows runner.
public static class KeyboardProbe {
    [StructLayout(LayoutKind.Sequential)]
    struct GuiThreadInfo {
        public int size, flags;
        public IntPtr active, focus, capture, menu, move, caret;
        public int left, top, right, bottom;
    }

    // INPUT is a union. Include MOUSEINPUT to get the native stride on both architectures.
    [StructLayout(LayoutKind.Sequential)]
    struct Mouse {
        public int x, y, data, flags, time;
        public UIntPtr extra;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct Key {
        public ushort vk, scan;
        public uint flags, time;
        public UIntPtr extra;
    }
    [StructLayout(LayoutKind.Explicit)]
    struct Payload {
        [FieldOffset(0)] public Key key;
        [FieldOffset(0)] public Mouse mouse;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct Input {
        public uint type;
        public Payload data;
    }

    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref GuiThreadInfo info);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr window, uint flag);
    [DllImport("user32.dll", SetLastError=true)]
    static extern uint SendInput(uint count, Input[] inputs, int size);

    public static IntPtr FocusWindow() {
        var info = new GuiThreadInfo { size = Marshal.SizeOf<GuiThreadInfo>() };
        return GetGUIThreadInfo(0, ref info) ? info.focus : IntPtr.Zero;
    }

    public static bool OwnsFocus(IntPtr window) {
        if (window == IntPtr.Zero) return false;
        var focus = FocusWindow();
        return GetForegroundWindow() == window &&
            focus != IntPtr.Zero && GetAncestor(focus, 2) == window;
    }

    public static void Press(IntPtr window, string name) {
        ushort scan = name == "Tab" ? (ushort)0x0f :
                      name == "Enter" ? (ushort)0x1c : throw new ArgumentException(nameof(name));
        var pair = new Input[2];
        for (int i = 0; i < pair.Length; ++i) {
            pair[i].type = 1; // INPUT_KEYBOARD
            pair[i].data.key.scan = scan;
            pair[i].data.key.flags = i == 0 ? 8u : 10u; // SCANCODE, then SCANCODE | KEYUP
        }
        if (!OwnsFocus(window)) throw new InvalidOperationException("Foreground keyboard target changed");
        uint sent = SendInput(2, pair, Marshal.SizeOf<Input>());
        if (sent != 2) throw new InvalidOperationException(
            $"SendInput {name}: {sent}/2 events, Win32 error {Marshal.GetLastWin32Error()}");
    }
}
