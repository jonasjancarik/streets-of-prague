//! Fixed-size first-fault witness for scripted observers; never cleared by a
//! Source retirement, clean later frame or device replacement.
use std::fmt::Write;
pub struct Fault { bytes: [u8;1024], len: usize }
impl Default for Fault { fn default()->Self { Self{bytes:[0;1024],len:0} } }
impl Fault {
    pub fn get(&self)->Option<&str> {
        (self.len!=0).then(||std::str::from_utf8(&self.bytes[..self.len]).expect("UTF-8 fault witness"))
    }
    pub fn record(&mut self,family:&str,message:&str) {
        if self.len!=0 { return; }
        let _=write!(self,"scripted {family}: {message}");
    }
}
impl std::fmt::Write for Fault {
    fn write_str(&mut self,text:&str)->std::fmt::Result {
        let mut count=text.len().min(self.bytes.len()-self.len);
        while !text.is_char_boundary(count) { count-=1; }
        self.bytes[self.len..self.len+count].copy_from_slice(&text.as_bytes()[..count]);
        self.len+=count;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_fault_survives_later_replacement_and_clean_observation() {
        let mut fault=Fault::default();assert_eq!(fault.get(),None);
        let mut producer=Some(String::from("original packet refused"));
        fault.record("water",producer.as_deref().unwrap());
        producer=None;assert!(producer.is_none());
        fault.record("tram","later failure");
        assert_eq!(fault.get(),Some("scripted water: original packet refused"));
    }
    #[test]
    fn unicode_fault_is_bounded_and_remains_valid_utf8() {
        let mut fault=Fault::default();fault.record("rail",&"ž🚋".repeat(500));
        let text=fault.get().unwrap();assert!(text.len()<=1024&&text.starts_with("scripted rail: ž🚋"));
        assert!(text.len()>1015);
    }
}
