using System;
using System.Text;
using System.Runtime.InteropServices;

// Native keys are sent only by the hosted Windows control and installed-app tests.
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

    [DllImport("user32.dll", SetLastError=true)]
    static extern bool PostMessage(IntPtr window, uint message, IntPtr key, IntPtr data);
    [DllImport("user32.dll", SetLastError=true)]
    static extern IntPtr OpenInputDesktop(uint flags, bool inherit, uint access);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr desktop);
    [DllImport("user32.dll")] static extern IntPtr GetThreadDesktop(uint thread);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool GetUserObjectInformation(IntPtr desktop, int index, StringBuilder value, int size, out int needed);

    [DllImport("wtsapi32.dll", SetLastError=true)]
    static extern bool WTSQuerySessionInformationW(IntPtr server, int session, int kind, out IntPtr value, out int size);
    [DllImport("wtsapi32.dll")] static extern void WTSFreeMemory(IntPtr value);

    static string SessionState() {
        // WTS_CURRENT_SESSION, WTSConnectState. Query no user or client data.
        if (!WTSQuerySessionInformationW(IntPtr.Zero, -1, 8, out var value, out int size))
            return "unavailable:" + Marshal.GetLastWin32Error();
        try {
            int state = size >= 4 ? Marshal.ReadInt32(value) : -1;
            return state == 0 ? "Active" : state == 4 ? "Disconnected" : state.ToString();
        } finally { WTSFreeMemory(value); }
    }

    static string DesktopName(IntPtr desktop) {
        var value = new StringBuilder(256);
        return desktop != IntPtr.Zero && GetUserObjectInformation(desktop, 2, value, value.Capacity * 2, out _)
            ? value.ToString() : "unavailable:" + Marshal.GetLastWin32Error();
    }

    public static string Desktops() {
        string session = SessionState();
        string current = DesktopName(GetThreadDesktop(GetCurrentThreadId()));
        var input = OpenInputDesktop(0, false, 1); // DESKTOP_READOBJECTS only
        try { return $"sessionState={session} threadDesktop={current} inputDesktop={DesktopName(input)}"; }
        finally { if (input != IntPtr.Zero) CloseDesktop(input); }
    }

    public static IntPtr FocusWindow() {
        var info = new GuiThreadInfo { size = Marshal.SizeOf<GuiThreadInfo>() };
        return GetGUIThreadInfo(0, ref info) ? info.focus : IntPtr.Zero;
    }

    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    static extern int GetClassName(IntPtr window, StringBuilder name, int length);
    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);

    public static string FocusDetails(IntPtr window) {
        var focus = FocusWindow();
        if (focus == IntPtr.Zero || GetAncestor(focus, 2) != window) return "focusOutsideApp";
        var name = new StringBuilder(128);
        GetClassName(focus, name, name.Capacity);
        uint thread = GetWindowThreadProcessId(focus, out uint pid);
        return $"class={name} focusPid={pid} focusThread={thread}";
    }

    public static bool OwnsFocus(IntPtr window) {
        if (window == IntPtr.Zero) return false;
        var focus = FocusWindow();
        return GetForegroundWindow() == window &&
            focus != IntPtr.Zero && GetAncestor(focus, 2) == window;
    }

    public static void Press(IntPtr window, string name, string route) {
        ushort vk = name == "Tab" ? (ushort)0x09 :
                      name == "Enter" ? (ushort)0x0d : throw new ArgumentException(nameof(name));
        ushort scan = vk == 9 ? (ushort)0x0f : (ushort)0x1c;
        if (route == "Window") {
            // Route native WM_KEYDOWN/UP to the current focus HWND only. The app
            // still has to perform tab traversal, activation and result focus.
            var target = FocusWindow();
            if (window == IntPtr.Zero || target == IntPtr.Zero || GetAncestor(target, 2) != window || GetForegroundWindow() != window)
                throw new InvalidOperationException("Lost focused child");
            int data = 1 | (scan << 16);
            if (!PostMessage(target, 0x100, (IntPtr)vk, (IntPtr)data) ||
                !PostMessage(target, 0x101, (IntPtr)vk, (IntPtr)(data | unchecked((int)0xc0000000))))
                throw new InvalidOperationException($"PostMessage {name}: Win32 error {Marshal.GetLastWin32Error()}");
            return;
        }
        if (route != "SendInput") throw new ArgumentException(nameof(route));
        var pair = new Input[2];
        for (int i = 0; i < pair.Length; ++i) {
            pair[i].type = 1; // INPUT_KEYBOARD
            // Supply both fields so WebView receives the same physical key
            // identity as the window-message control, not a zero scan code.
            pair[i].data.key.vk = vk;
            pair[i].data.key.scan = scan;
            pair[i].data.key.flags = i == 0 ? 0u : 2u; // virtual-key down, then KEYUP
        }
        if (!OwnsFocus(window)) throw new InvalidOperationException("Foreground keyboard target changed");
        uint sent = SendInput(2, pair, Marshal.SizeOf<Input>());
        if (sent != 2) throw new InvalidOperationException(
            $"SendInput {name}: {sent}/2 events, Win32 error {Marshal.GetLastWin32Error()}");
    }
}
