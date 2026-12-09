pub struct PcmWindow {
    samples: Vec<f32>,
    next: usize,
    count: usize,
}

impl PcmWindow {
    pub fn new(size: usize) -> Self {
        assert!(size > 0);
        Self {
            samples: vec![0.0; size],
            next: 0,
            count: 0,
        }
    }

    pub fn push(&mut self, block: &[f32]) {
        let capacity = self.samples.len();
        let block = &block[block.len().saturating_sub(capacity)..];
        let first = block.len().min(capacity - self.next);
        self.samples[self.next..self.next + first].copy_from_slice(&block[..first]);
        self.samples[..block.len() - first].copy_from_slice(&block[first..]);
        self.next = (self.next + block.len()) % capacity;
        self.count = (self.count + block.len()).min(capacity);
    }

    pub fn clear(&mut self) {
        self.samples.fill(0.0);
        self.next = 0;
        self.count = 0;
    }

    pub fn snapshot(&self, result: &mut [f32]) {
        assert_eq!(result.len(), self.samples.len());
        let tail = self.samples.len() - self.next;
        result[..tail].copy_from_slice(&self.samples[self.next..]);
        result[tail..].copy_from_slice(&self.samples[..self.next]);
    }

    pub fn is_full(&self) -> bool {
        self.count == self.samples.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_and_keeps_newest_samples_in_order() {
        let mut ring = PcmWindow::new(4);
        let mut snapshot = [0.0; 4];
        ring.push(&[1.0, 2.0]);
        ring.snapshot(&mut snapshot);
        assert_eq!(snapshot, [0.0, 0.0, 1.0, 2.0]);
        ring.push(&[3.0, 4.0, 5.0]);
        ring.snapshot(&mut snapshot);
        assert_eq!(snapshot, [2.0, 3.0, 4.0, 5.0]);
        ring.push(&[6.0, 7.0, 8.0, 9.0, 10.0]);
        ring.snapshot(&mut snapshot);
        assert_eq!(snapshot, [7.0, 8.0, 9.0, 10.0]);
    }
}
