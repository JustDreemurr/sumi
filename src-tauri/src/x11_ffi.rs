#![allow(non_camel_case_types, non_upper_case_globals, dead_code)]

use std::ffi::{c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void};

pub type Display = c_void;
pub type Window = c_ulong;
pub type Drawable = c_ulong;
pub type Pixmap = c_ulong;
pub type Atom = c_ulong;
pub type Colormap = c_ulong;
pub type Visual = c_void;
pub type Screen = c_void;
pub type Damage = c_ulong;
pub type XserverRegion = c_ulong;
pub type KeySym = c_ulong;
pub type Time = c_ulong;
pub type Bool = c_int;
pub type Status = c_int;

pub const False: Bool = 0;
pub const True: Bool = 1;
pub const InputOutput: c_int = 1;
pub const IsViewable: c_int = 2;
pub const LSBFirst: c_int = 0;
pub const ZPixmap: c_int = 2;
pub const AllPlanes: c_ulong = !0;
pub const AnyPropertyType: Atom = 0;
pub const CurrentTime: Time = 0;
pub const RevertToPointerRoot: c_int = 1;
pub const CompositeRedirectAutomatic: c_int = 0;
pub const XDamageReportNonEmpty: c_int = 3;
pub const XDamageNotify: c_int = 0;

pub const KeyPress: c_int = 2;
pub const KeyRelease: c_int = 3;
pub const ButtonPress: c_int = 4;
pub const ButtonRelease: c_int = 5;
pub const MotionNotify: c_int = 6;
pub const UnmapNotify: c_int = 18;
pub const DestroyNotify: c_int = 17;
pub const ConfigureNotify: c_int = 22;

pub const KeyPressMask: c_long = 1 << 0;
pub const KeyReleaseMask: c_long = 1 << 1;
pub const ButtonPressMask: c_long = 1 << 2;
pub const ButtonReleaseMask: c_long = 1 << 3;
pub const PointerMotionMask: c_long = 1 << 6;
pub const StructureNotifyMask: c_long = 1 << 17;

pub const ShiftMask: c_uint = 1 << 0;
pub const ControlMask: c_uint = 1 << 2;
pub const Mod1Mask: c_uint = 1 << 3;
pub const Button1Mask: c_uint = 1 << 8;

pub const XK_Shift_L: KeySym = 0xffe1;
pub const XK_Shift_R: KeySym = 0xffe2;
pub const XK_Control_L: KeySym = 0xffe3;
pub const XK_Control_R: KeySym = 0xffe4;
pub const XK_Alt_L: KeySym = 0xffe9;
pub const XK_Alt_R: KeySym = 0xffea;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XWindowAttributes {
    pub x: c_int,
    pub y: c_int,
    pub width: c_int,
    pub height: c_int,
    pub border_width: c_int,
    pub depth: c_int,
    pub visual: *mut Visual,
    pub root: Window,
    pub c_class: c_int,
    pub bit_gravity: c_int,
    pub win_gravity: c_int,
    pub backing_store: c_int,
    pub backing_planes: c_ulong,
    pub backing_pixel: c_ulong,
    pub save_under: Bool,
    pub colormap: Colormap,
    pub map_installed: Bool,
    pub map_state: c_int,
    pub all_event_masks: c_long,
    pub your_event_mask: c_long,
    pub do_not_propagate_mask: c_long,
    pub override_redirect: Bool,
    pub screen: *mut Screen,
}

#[repr(C)]
pub struct XImage {
    pub width: c_int,
    pub height: c_int,
    pub xoffset: c_int,
    pub format: c_int,
    pub data: *mut c_char,
    pub byte_order: c_int,
    pub bitmap_unit: c_int,
    pub bitmap_bit_order: c_int,
    pub bitmap_pad: c_int,
    pub depth: c_int,
    pub bytes_per_line: c_int,
    pub bits_per_pixel: c_int,
    pub red_mask: c_ulong,
    pub green_mask: c_ulong,
    pub blue_mask: c_ulong,
    pub obdata: *mut c_char,
    pub f_create_image: *const c_void,
    pub f_destroy_image: Option<unsafe extern "C" fn(*mut XImage) -> c_int>,
    pub f_get_pixel: *const c_void,
    pub f_put_pixel: *const c_void,
    pub f_sub_image: *const c_void,
    pub f_add_pixel: *const c_void,
}

#[repr(C)]
pub struct XClassHint {
    pub res_name: *mut c_char,
    pub res_class: *mut c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XErrorEvent {
    pub kind: c_int,
    pub display: *mut Display,
    pub resourceid: c_ulong,
    pub serial: c_ulong,
    pub error_code: c_uchar,
    pub request_code: c_uchar,
    pub minor_code: c_uchar,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XButtonEvent {
    pub kind: c_int,
    pub serial: c_ulong,
    pub send_event: Bool,
    pub display: *mut Display,
    pub window: Window,
    pub root: Window,
    pub subwindow: Window,
    pub time: Time,
    pub x: c_int,
    pub y: c_int,
    pub x_root: c_int,
    pub y_root: c_int,
    pub state: c_uint,
    pub button: c_uint,
    pub same_screen: Bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XKeyEvent {
    pub kind: c_int,
    pub serial: c_ulong,
    pub send_event: Bool,
    pub display: *mut Display,
    pub window: Window,
    pub root: Window,
    pub subwindow: Window,
    pub time: Time,
    pub x: c_int,
    pub y: c_int,
    pub x_root: c_int,
    pub y_root: c_int,
    pub state: c_uint,
    pub keycode: c_uint,
    pub same_screen: Bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union XEvent {
    pub kind: c_int,
    pub xbutton: XButtonEvent,
    pub xkey: XKeyEvent,
    pub pad: [c_long; 24],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XShmSegmentInfo {
    pub shmseg: c_ulong,
    pub shmid: c_int,
    pub shmaddr: *mut c_char,
    pub read_only: Bool,
}

pub type XErrorHandler = Option<unsafe extern "C" fn(*mut Display, *mut XErrorEvent) -> c_int>;

// XCB + DRI3 FFI
pub type xcb_connection_t = c_void;
pub type xcb_extension_t = c_void;
pub type xcb_pixmap_t = u32;

#[repr(C)]
pub struct xcb_generic_error_t {
    pub response_type: u8,
    pub error_code: u8,
    pub sequence: u16,
    pub resource_id: u32,
    pub minor_code: u16,
    pub major_code: u8,
    pub pad0: u8,
    pub pad: [u32; 5],
    pub full_sequence: u32,
}

#[repr(C)]
pub struct xcb_query_extension_reply_t {
    pub response_type: u8,
    pub pad0: u8,
    pub sequence: u16,
    pub length: u32,
    pub present: u8,
    pub major_opcode: u8,
    pub first_event: u8,
    pub first_error: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct xcb_dri3_buffers_from_pixmap_cookie_t {
    pub sequence: c_uint,
}

#[repr(C)]
pub struct xcb_dri3_buffers_from_pixmap_reply_t {
    pub response_type: u8,
    pub nfd: u8,
    pub sequence: u16,
    pub length: u32,
    pub width: u16,
    pub height: u16,
    pub pad0: [u8; 4],
    pub modifier: u64,
    pub depth: u8,
    pub bpp: u8,
    pub pad1: [u8; 6],
}

// EGL FFI
pub type EGLDisplay = *mut c_void;
pub type EGLContext = *mut c_void;
pub type EGLImageKHR = *mut c_void;
pub type EGLClientBuffer = *mut c_void;
pub type EGLenum = c_uint;
pub type EGLint = i32;
pub type EGLBoolean = c_uint;

pub const EGL_NO_DISPLAY: EGLDisplay = std::ptr::null_mut();
pub const EGL_NO_CONTEXT: EGLContext = std::ptr::null_mut();
pub const EGL_EXTENSIONS: EGLint = 0x3055;
pub const EGL_NONE: EGLint = 0x3038;
pub const EGL_WIDTH: EGLint = 0x3057;
pub const EGL_HEIGHT: EGLint = 0x3056;
pub const EGL_LINUX_DMA_BUF_EXT: EGLenum = 0x3270;
pub const EGL_LINUX_DRM_FOURCC_EXT: EGLint = 0x3271;
pub const EGL_DMA_BUF_PLANE0_FD_EXT: EGLint = 0x3272;
pub const EGL_DMA_BUF_PLANE0_OFFSET_EXT: EGLint = 0x3273;
pub const EGL_DMA_BUF_PLANE0_PITCH_EXT: EGLint = 0x3274;
pub const EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT: EGLint = 0x3443;
pub const EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT: EGLint = 0x3444;

extern "C" {
    pub fn XOpenDisplay(display_name: *const c_char) -> *mut Display;
    pub fn XCloseDisplay(display: *mut Display) -> c_int;
    pub fn XDefaultScreen(display: *mut Display) -> c_int;
    pub fn XDefaultVisual(display: *mut Display, screen_number: c_int) -> *mut Visual;
    pub fn XDefaultDepth(display: *mut Display, screen_number: c_int) -> c_int;
    pub fn XDefaultRootWindow(display: *mut Display) -> Window;
    pub fn XSelectInput(display: *mut Display, w: Window, event_mask: c_long) -> c_int;
    pub fn XDisplayWidth(display: *mut Display, screen_number: c_int) -> c_int;
    pub fn XDisplayHeight(display: *mut Display, screen_number: c_int) -> c_int;
    pub fn XDisplayString(display: *mut Display) -> *mut c_char;
    pub fn XSetErrorHandler(handler: XErrorHandler) -> XErrorHandler;
    pub fn XSync(display: *mut Display, discard: Bool) -> c_int;
    pub fn XFlush(display: *mut Display) -> c_int;
    pub fn XPending(display: *mut Display) -> c_int;
    pub fn XNextEvent(display: *mut Display, event_return: *mut XEvent) -> c_int;
    pub fn XGetWindowAttributes(
        display: *mut Display,
        w: Window,
        attrs: *mut XWindowAttributes,
    ) -> Status;
    pub fn XQueryTree(
        display: *mut Display,
        w: Window,
        root_return: *mut Window,
        parent_return: *mut Window,
        children_return: *mut *mut Window,
        nchildren_return: *mut c_uint,
    ) -> Status;
    pub fn XInternAtom(display: *mut Display, atom_name: *const c_char, only_if_exists: Bool) -> Atom;
    pub fn XGetWindowProperty(
        display: *mut Display,
        w: Window,
        property: Atom,
        long_offset: c_long,
        long_length: c_long,
        delete: Bool,
        req_type: Atom,
        actual_type_return: *mut Atom,
        actual_format_return: *mut c_int,
        nitems_return: *mut c_ulong,
        bytes_after_return: *mut c_ulong,
        prop_return: *mut *mut c_uchar,
    ) -> c_int;
    pub fn XFetchName(display: *mut Display, w: Window, window_name_return: *mut *mut c_char) -> Status;
    pub fn XGetClassHint(display: *mut Display, w: Window, class_hints_return: *mut XClassHint) -> Status;
    pub fn XFree(data: *mut c_void) -> c_int;
    pub fn XFreePixmap(display: *mut Display, pixmap: Pixmap) -> c_int;
    pub fn XGetImage(
        display: *mut Display,
        d: Drawable,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
        plane_mask: c_ulong,
        format: c_int,
    ) -> *mut XImage;
    pub fn XGetInputFocus(
        display: *mut Display,
        focus_return: *mut Window,
        revert_to_return: *mut c_int,
    ) -> c_int;
    pub fn XSetInputFocus(
        display: *mut Display,
        focus: Window,
        revert_to: c_int,
        time: Time,
    ) -> c_int;
    pub fn XQueryPointer(
        display: *mut Display,
        w: Window,
        root_return: *mut Window,
        child_return: *mut Window,
        root_x_return: *mut c_int,
        root_y_return: *mut c_int,
        win_x_return: *mut c_int,
        win_y_return: *mut c_int,
        mask_return: *mut c_uint,
    ) -> Bool;
    pub fn XTranslateCoordinates(
        display: *mut Display,
        src_w: Window,
        dest_w: Window,
        src_x: c_int,
        src_y: c_int,
        dest_x_return: *mut c_int,
        dest_y_return: *mut c_int,
        child_return: *mut Window,
    ) -> Bool;
    pub fn XSendEvent(
        display: *mut Display,
        w: Window,
        propagate: Bool,
        event_mask: c_long,
        event_send: *mut XEvent,
    ) -> Status;
    pub fn XWarpPointer(
        display: *mut Display,
        src_w: Window,
        dest_w: Window,
        src_x: c_int,
        src_y: c_int,
        src_width: c_uint,
        src_height: c_uint,
        dest_x: c_int,
        dest_y: c_int,
    ) -> c_int;
    pub fn XKeysymToKeycode(display: *mut Display, keysym: KeySym) -> u8;
    pub fn XSetAuthorization(
        name: *mut c_char,
        namelen: c_int,
        data: *mut c_char,
        datalen: c_int,
    );

    // XComposite
    pub fn XCompositeQueryExtension(
        dpy: *mut Display,
        event_base_return: *mut c_int,
        error_base_return: *mut c_int,
    ) -> Bool;
    pub fn XCompositeRedirectWindow(dpy: *mut Display, window: Window, update: c_int);
    pub fn XCompositeUnredirectWindow(dpy: *mut Display, window: Window, update: c_int);
    pub fn XCompositeNameWindowPixmap(dpy: *mut Display, window: Window) -> Pixmap;

    // XDamage
    pub fn XDamageQueryExtension(
        dpy: *mut Display,
        event_base_return: *mut c_int,
        error_base_return: *mut c_int,
    ) -> Bool;
    pub fn XDamageCreate(dpy: *mut Display, drawable: Drawable, level: c_int) -> Damage;
    pub fn XDamageDestroy(dpy: *mut Display, damage: Damage);
    pub fn XDamageSubtract(
        dpy: *mut Display,
        damage: Damage,
        repair: XserverRegion,
        parts: XserverRegion,
    );

    // XTest
    pub fn XTestFakeMotionEvent(
        dpy: *mut Display,
        screen: c_int,
        x: c_int,
        y: c_int,
        delay: c_ulong,
    ) -> c_int;
    pub fn XTestFakeButtonEvent(
        dpy: *mut Display,
        button: c_uint,
        is_press: Bool,
        delay: c_ulong,
    ) -> c_int;
    pub fn XTestFakeKeyEvent(
        dpy: *mut Display,
        keycode: c_uint,
        is_press: Bool,
        delay: c_ulong,
    ) -> c_int;

    // MIT-SHM (libXext)
    pub fn XShmQueryExtension(dpy: *mut Display) -> Bool;
    pub fn XShmCreateImage(
        dpy: *mut Display,
        visual: *mut Visual,
        depth: c_uint,
        format: c_int,
        data: *mut c_char,
        shminfo: *mut XShmSegmentInfo,
        width: c_uint,
        height: c_uint,
    ) -> *mut XImage;
    pub fn XShmAttach(dpy: *mut Display, shminfo: *mut XShmSegmentInfo) -> Status;
    pub fn XShmDetach(dpy: *mut Display, shminfo: *mut XShmSegmentInfo) -> Status;
    pub fn XShmGetImage(
        dpy: *mut Display,
        d: Drawable,
        image: *mut XImage,
        x: c_int,
        y: c_int,
        plane_mask: c_ulong,
    ) -> Bool;

    // X11-XCB + DRI3
    pub fn XGetXCBConnection(dpy: *mut Display) -> *mut xcb_connection_t;
    pub static mut xcb_dri3_id: c_int;
    pub fn xcb_get_extension_data(
        c: *mut xcb_connection_t,
        ext: *mut xcb_extension_t,
    ) -> *const xcb_query_extension_reply_t;
    pub fn xcb_dri3_buffers_from_pixmap(
        c: *mut xcb_connection_t,
        pixmap: xcb_pixmap_t,
    ) -> xcb_dri3_buffers_from_pixmap_cookie_t;
    pub fn xcb_dri3_buffers_from_pixmap_reply(
        c: *mut xcb_connection_t,
        cookie: xcb_dri3_buffers_from_pixmap_cookie_t,
        e: *mut *mut xcb_generic_error_t,
    ) -> *mut xcb_dri3_buffers_from_pixmap_reply_t;
    pub fn xcb_dri3_buffers_from_pixmap_reply_fds(
        c: *mut xcb_connection_t,
        reply: *mut xcb_dri3_buffers_from_pixmap_reply_t,
    ) -> *mut c_int;
    pub fn xcb_dri3_buffers_from_pixmap_strides(
        r: *const xcb_dri3_buffers_from_pixmap_reply_t,
    ) -> *mut u32;
    pub fn xcb_dri3_buffers_from_pixmap_strides_length(
        r: *const xcb_dri3_buffers_from_pixmap_reply_t,
    ) -> c_int;
    pub fn xcb_dri3_buffers_from_pixmap_offsets(
        r: *const xcb_dri3_buffers_from_pixmap_reply_t,
    ) -> *mut u32;
    pub fn xcb_dri3_buffers_from_pixmap_offsets_length(
        r: *const xcb_dri3_buffers_from_pixmap_reply_t,
    ) -> c_int;

    // EGL
    pub fn eglGetCurrentDisplay() -> EGLDisplay;
    pub fn eglQueryString(dpy: EGLDisplay, name: EGLint) -> *const c_char;
    pub fn eglGetProcAddress(procname: *const c_char) -> *const c_void;
}

pub unsafe fn destroy_ximage(img: *mut XImage) {
    if !img.is_null() {
        if let Some(destroy) = (*img).f_destroy_image {
            destroy(img);
        }
    }
}

#[cfg(test)]
mod abi_tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn verify_x11_struct_layouts() {
        assert_eq!(size_of::<XWindowAttributes>(), 136);
        assert_eq!(offset_of!(XWindowAttributes, c_class), 40);
        assert_eq!(offset_of!(XWindowAttributes, map_state), 92);
        assert_eq!(size_of::<XImage>(), 136);
        assert_eq!(offset_of!(XImage, data), 16);
        assert_eq!(offset_of!(XImage, byte_order), 24);
        assert_eq!(offset_of!(XImage, bytes_per_line), 44);
        assert_eq!(offset_of!(XImage, bits_per_pixel), 48);
        assert_eq!(size_of::<XEvent>(), 192);
        assert_eq!(size_of::<XButtonEvent>(), 96);
        assert_eq!(offset_of!(XButtonEvent, state), 80);
        assert_eq!(offset_of!(XButtonEvent, button), 84);
        assert_eq!(size_of::<XKeyEvent>(), 96);
        assert_eq!(offset_of!(XKeyEvent, keycode), 84);
        assert_eq!(size_of::<XErrorEvent>(), 40);
        assert_eq!(offset_of!(XErrorEvent, error_code), 32);
        assert_eq!(size_of::<xcb_dri3_buffers_from_pixmap_reply_t>(), 32);
        assert_eq!(offset_of!(xcb_dri3_buffers_from_pixmap_reply_t, modifier), 16);
        assert_eq!(offset_of!(xcb_dri3_buffers_from_pixmap_reply_t, bpp), 25);
        assert_eq!(size_of::<xcb_query_extension_reply_t>(), 12);
        assert_eq!(offset_of!(xcb_query_extension_reply_t, present), 8);
        assert_eq!(size_of::<XShmSegmentInfo>(), 32);
        assert_eq!(offset_of!(XShmSegmentInfo, shmseg), 0);
        assert_eq!(offset_of!(XShmSegmentInfo, shmid), 8);
        assert_eq!(offset_of!(XShmSegmentInfo, shmaddr), 16);
        assert_eq!(offset_of!(XShmSegmentInfo, read_only), 24);
    }
}
