use super::{controls::*, *};
use windows::Win32::System::{
    Com::SAFEARRAY,
    Ole::{SafeArrayCreateVector, SafeArrayDestroy, SafeArrayPutElement},
    Variant::VT_I4,
};
use windows_core::{BOOL, IUnknownImpl, Interface, PCWSTR};

fn error(code: u32) -> windows_core::Error {
    windows_core::HRESULT(code as i32).into()
}
fn stale() -> windows_core::Error {
    error(UIA_E_ELEMENTNOTAVAILABLE)
}
fn unsupported() -> windows_core::Error {
    error(UIA_E_NOTSUPPORTED)
}
fn none<T>() -> Result<T> {
    Err(windows_core::Error::empty())
}
fn bounds([x, y, r, b]: [f64; 4]) -> UiaRect {
    UiaRect {
        left: x,
        top: y,
        width: r - x,
        height: b - y,
    }
}

impl WindowStatus {
    fn tree(&self) -> Result<std::sync::MutexGuard<'_, Tree>> {
        let guard = self.controls.lock().map_err(|_| stale())?;
        if self.hwnd.load(Ordering::Acquire) == 0 {
            return Err(stale());
        }
        Ok(guard)
    }
}

impl Root_Impl {
    fn find(
        &self,
        which: impl FnOnce(&[Control]) -> Option<usize>,
    ) -> Result<IRawElementProviderFragment> {
        let tree = self.0.tree()?;
        let Some(index) = which(&tree.picture.controls) else {
            return none();
        };
        let generation = tree.generation;
        drop(tree);
        Ok(Child {
            root: self.to_interface(),
            status: self.0.clone(),
            generation,
            index,
        }
        .into())
    }
}
impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        self.find(|rows| {
            rows.iter().position(|c| {
                let [l, t, r, b] = c.rect;
                (l..r).contains(&x) && (t..b).contains(&y)
            })
        })
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        self.find(|rows| rows.iter().position(|c| c.focused))
    }
}
impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        self.find(|rows| {
            if d == NavigateDirection_FirstChild {
                (!rows.is_empty()).then_some(0)
            } else if d == NavigateDirection_LastChild {
                rows.len().checked_sub(1)
            } else {
                None
            }
        })
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(bounds(self.0.tree()?.picture.bounds))
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        Err(unsupported())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.to_interface())
    }
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IInvokeProvider,
    IToggleProvider,
    IValueProvider,
    IRangeValueProvider
)]
struct Child {
    root: IRawElementProviderFragment,
    status: Arc<WindowStatus>,
    generation: u64,
    index: usize,
}
impl Child_Impl {
    fn tree(&self) -> Result<std::sync::MutexGuard<'_, Tree>> {
        let tree = self.status.tree()?;
        if tree.generation != self.generation || self.index >= tree.picture.controls.len() {
            return Err(stale());
        }
        Ok(tree)
    }
    fn control(&self) -> Result<Control> {
        Ok(self.tree()?.picture.controls[self.index].clone())
    }
    fn request(&self, action: Action) -> Result<()> {
        let mut tree = self.tree()?;
        let c = &tree.picture.controls[self.index];
        if !c.enabled && action != Action::Focus {
            return Err(error(UIA_E_ELEMENTNOTENABLED));
        }
        if action == Action::Focus && c.focused {
            return Ok(());
        }
        if !tree.enqueue(self.index, action) {
            return Err(error(UIA_E_INVALIDOPERATION));
        }
        drop(tree);
        if let Some(wake) = self.status.wake.get() {
            wake();
        }
        Ok(())
    }
    fn range(&self) -> Result<[i32; 4]> {
        match self.control()?.kind {
            Kind::Slider {
                value,
                min,
                max,
                step,
            } => Ok([value, min, max, step]),
            _ => Err(unsupported()),
        }
    }
}
impl IRawElementProviderFragment_Impl for Child_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let count = self.tree()?.picture.controls.len();
        if d == NavigateDirection_Parent {
            return Ok(self.root.clone());
        }
        let index = if d == NavigateDirection_NextSibling && self.index + 1 < count {
            self.index + 1
        } else if d == NavigateDirection_PreviousSibling && self.index > 0 {
            self.index - 1
        } else {
            return none();
        };
        Ok(Child {
            root: self.root.clone(),
            status: self.status.clone(),
            generation: self.generation,
            index,
        }
        .into())
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        drop(self.tree()?);
        let ids = [
            UiaAppendRuntimeId as i32,
            (self.generation >> 32) as i32,
            self.generation as i32,
            self.index as i32,
        ];
        // SAFETY: all indices are in bounds for this VT_I4 vector. Ownership
        // passes to UIA on success. A partial array is destroyed on failure.
        unsafe {
            let array = SafeArrayCreateVector(VT_I4, 0, ids.len() as u32);
            if array.is_null() {
                return Err(windows::Win32::Foundation::E_OUTOFMEMORY.into());
            }
            for (i, id) in ids.iter().enumerate() {
                if let Err(e) =
                    SafeArrayPutElement(array, &(i as i32), std::ptr::from_ref(id).cast())
                {
                    let _ = SafeArrayDestroy(array);
                    return Err(e);
                }
            }
            Ok(array)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(bounds(self.control()?.rect))
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        drop(self.tree()?);
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        self.request(Action::Focus)
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        drop(self.tree()?);
        self.root.cast()
    }
}
impl IRawElementProviderSimple_Impl for Child_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        none()
    }
    fn GetPatternProvider(&self, id: UIA_PATTERN_ID) -> Result<IUnknown> {
        let c = self.control()?;
        match c.kind {
            Kind::Slider { .. } if id == UIA_RangeValuePatternId => {
                self.to_interface::<IRangeValueProvider>().cast()
            }
            Kind::Switch(_) if id == UIA_TogglePatternId => {
                self.to_interface::<IToggleProvider>().cast()
            }
            Kind::Choice if id == UIA_ValuePatternId => {
                self.to_interface::<IValueProvider>().cast()
            }
            Kind::Button | Kind::Choice if id == UIA_InvokePatternId => {
                self.to_interface::<IInvokeProvider>().cast()
            }
            _ => none(),
        }
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let c = self.control()?;
        let ty = match c.kind {
            Kind::Slider { .. } => UIA_SliderControlTypeId,
            Kind::Switch(_) => UIA_CheckBoxControlTypeId,
            Kind::Button | Kind::Choice => UIA_ButtonControlTypeId,
        };
        Ok(if id == UIA_NamePropertyId {
            VARIANT::from(c.name.as_str())
        } else if id == UIA_ControlTypePropertyId {
            VARIANT::from(ty.0)
        } else if id == UIA_IsEnabledPropertyId {
            VARIANT::from(c.enabled)
        } else if id == UIA_HasKeyboardFocusPropertyId {
            VARIANT::from(c.focused)
        } else if id == UIA_IsKeyboardFocusablePropertyId
            || id == UIA_IsControlElementPropertyId
            || id == UIA_IsContentElementPropertyId
        {
            VARIANT::from(true)
        } else if id == UIA_ItemStatusPropertyId
            || (id == UIA_ValueValuePropertyId && c.kind == Kind::Choice)
        {
            VARIANT::from(c.value.as_str())
        } else if id == UIA_IsOffscreenPropertyId {
            VARIANT::from(false)
        } else if id == UIA_AutomationIdPropertyId
            && let Some(bus) = c.bus
        {
            VARIANT::from(format!("sop.Audio.volume.{}", bus.as_str()).as_str())
        } else if id == UIA_AutomationIdPropertyId {
            let tree = self.tree()?;
            VARIANT::from(
                format!(
                    "sop.{:?}.{}.{}",
                    tree.picture.panel, tree.picture.page, c.item
                )
                .as_str(),
            )
        } else {
            VARIANT::default()
        })
    }
}
impl IInvokeProvider_Impl for Child_Impl {
    fn Invoke(&self) -> Result<()> {
        if !matches!(self.control()?.kind, Kind::Button | Kind::Choice) {
            return Err(unsupported());
        }
        self.request(Action::Activate)
    }
}
impl IToggleProvider_Impl for Child_Impl {
    fn Toggle(&self) -> Result<()> {
        self.ToggleState()?;
        self.request(Action::Activate)
    }
    fn ToggleState(&self) -> Result<ToggleState> {
        match self.control()?.kind {
            Kind::Switch(on) => Ok(if on { ToggleState_On } else { ToggleState_Off }),
            _ => Err(unsupported()),
        }
    }
}
impl IValueProvider_Impl for Child_Impl {
    fn Value(&self) -> Result<BSTR> {
        Ok(BSTR::from(self.control()?.value.as_str()))
    }
    fn SetValue(&self, _: &PCWSTR) -> Result<()> {
        drop(self.tree()?);
        Err(error(UIA_E_INVALIDOPERATION))
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        drop(self.tree()?);
        Ok(true.into())
    }
}
impl IRangeValueProvider_Impl for Child_Impl {
    fn Value(&self) -> Result<f64> {
        Ok(self.range()?[0].into())
    }
    fn Minimum(&self) -> Result<f64> {
        Ok(self.range()?[1].into())
    }
    fn Maximum(&self) -> Result<f64> {
        Ok(self.range()?[2].into())
    }
    fn SmallChange(&self) -> Result<f64> {
        Ok(self.range()?[3].into())
    }
    fn LargeChange(&self) -> Result<f64> {
        Ok((4 * self.range()?[3]).into())
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok((!self.control()?.enabled).into())
    }
    fn SetValue(&self, value: f64) -> Result<()> {
        let [_, min, max, step] = self.range()?;
        if !(f64::from(min)..=f64::from(max)).contains(&value) {
            return Err(windows::Win32::Foundation::E_INVALIDARG.into());
        }
        let snapped = min + ((value - f64::from(min)) / f64::from(step)).round() as i32 * step;
        self.request(Action::Set(snapped))
    }
}

impl Link {
    pub(super) fn publish_controls(&self, picture: Picture, listening: bool) {
        let Ok(mut tree) = self.status.tree() else {
            return;
        };
        if tree.picture == picture {
            return;
        }
        let old = if listening {
            Some(tree.picture.controls.clone())
        } else {
            None
        };
        let (changed, focus) = tree.publish(picture);
        let generation = tree.generation;
        let updates: Vec<_> = old
            .iter()
            .flatten()
            .zip(&tree.picture.controls)
            .enumerate()
            .filter(|(_, (a, b))| !changed && (a.value != b.value || a.enabled != b.enabled))
            .map(|(i, (a, b))| (i, a.clone(), b.clone()))
            .collect();
        drop(tree);
        if !listening {
            return;
        }
        // No lock spans a UIA call. UIA can reenter providers on this thread.
        let Ok(root) = self.provider.cast::<IRawElementProviderFragment>() else {
            return;
        };
        let child = |index| -> IRawElementProviderSimple {
            Child {
                root: root.clone(),
                status: self.status.clone(),
                generation,
                index,
            }
            .into()
        };
        // SAFETY: all COM owners and property variants live through their
        // synchronous calls. ChildrenInvalidated takes no runtime ID.
        unsafe {
            if changed {
                let _ = UiaRaiseStructureChangedEvent(
                    &self.provider,
                    StructureChangeType_ChildrenInvalidated,
                    std::ptr::null_mut(),
                    0,
                );
            }
            if let Some(i) = focus {
                let _ = UiaRaiseAutomationEvent(&child(i), UIA_AutomationFocusChangedEventId);
            }
            for (i, a, b) in updates {
                if a.enabled != b.enabled {
                    let _ = UiaRaiseAutomationPropertyChangedEvent(
                        &child(i),
                        UIA_IsEnabledPropertyId,
                        &VARIANT::from(a.enabled),
                        &VARIANT::from(b.enabled),
                    );
                }
                if a.value == b.value {
                    continue;
                }
                let (property, before, after) = match (a.kind, b.kind) {
                    (Kind::Slider { value: v, .. }, Kind::Slider { value: w, .. }) => (
                        UIA_RangeValueValuePropertyId,
                        VARIANT::from(f64::from(v)),
                        VARIANT::from(f64::from(w)),
                    ),
                    (Kind::Switch(v), Kind::Switch(w)) => (
                        UIA_ToggleToggleStatePropertyId,
                        VARIANT::from(i32::from(v)),
                        VARIANT::from(i32::from(w)),
                    ),
                    _ => (
                        if b.kind == Kind::Choice {
                            UIA_ValueValuePropertyId
                        } else {
                            UIA_ItemStatusPropertyId
                        },
                        VARIANT::from(a.value.as_str()),
                        VARIANT::from(b.value.as_str()),
                    ),
                };
                let _ =
                    UiaRaiseAutomationPropertyChangedEvent(&child(i), property, &before, &after);
            }
        }
    }
}
