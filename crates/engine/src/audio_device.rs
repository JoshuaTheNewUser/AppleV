//! Windows 7-safe CPAL device selection.
//!
//! CPAL 0.18's virtual default-device handle activates through the
//! Windows 8+ ActivateAudioInterfaceAsync API. On Windows 7, select a
//! concrete enumerated endpoint instead; CPAL opens that endpoint through
//! IMMDevice::Activate, which is available on Windows 7.

use cpal::traits::HostTrait;

pub(crate) fn default_output(host: &cpal::Host) -> Option<cpal::Device> {
    #[cfg(feature = "windows7")]
    {
        return host.output_devices().ok()?.next();
    }
    #[cfg(not(feature = "windows7"))]
    {
        host.default_output_device()
    }
}

pub(crate) fn default_input(host: &cpal::Host) -> Option<cpal::Device> {
    #[cfg(feature = "windows7")]
    {
        return host.input_devices().ok()?.next();
    }
    #[cfg(not(feature = "windows7"))]
    {
        host.default_input_device()
    }
}
