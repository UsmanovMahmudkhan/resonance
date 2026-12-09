use std::{cell::Cell, rc::Rc};

use wgpu::*;

pub struct GpuTimer {
    queries: QuerySet,
    resolve: Buffer,
    readback: Buffer,
    period: f64,
    frames: u32,
    reading: Rc<Cell<bool>>,
    duration: Rc<Cell<Option<f64>>>,
}

impl GpuTimer {
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let queries = device.create_query_set(&QuerySetDescriptor {
            label: Some("GPU scene timer"),
            ty: QueryType::Timestamp,
            count: 2,
        });
        let buffer = |usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some("GPU timing sample"),
                size: 16,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            queries,
            resolve: buffer(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC),
            readback: buffer(BufferUsages::MAP_READ | BufferUsages::COPY_DST),
            period: f64::from(queue.get_timestamp_period()) / 1_000_000.0,
            frames: 0,
            reading: Rc::default(),
            duration: Rc::default(),
        }
    }

    pub fn sample(&mut self) -> bool {
        self.frames = (self.frames + 1) % 45;
        self.frames == 1 && !self.reading.get()
    }

    pub fn timestamps(&self) -> RenderPassTimestampWrites<'_> {
        RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: Some(1),
        }
    }

    pub fn resolve(&self, encoder: &mut CommandEncoder) {
        encoder.resolve_query_set(&self.queries, 0..2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.readback, 0, 16);
    }

    pub fn read(&self) {
        self.reading.set(true);
        let buffer = self.readback.clone();
        let duration = self.duration.clone();
        let reading = self.reading.clone();
        let period = self.period;
        self.readback
            .slice(..)
            .map_async(MapMode::Read, move |result| {
                if result.is_ok() {
                    if let Ok(bytes) = buffer.slice(..).get_mapped_range() {
                        let times: [u64; 2] = bytemuck::pod_read_unaligned(&bytes);
                        let elapsed = times[1].saturating_sub(times[0]) as f64 * period;
                        duration.set(Some(elapsed));
                    }
                    buffer.unmap();
                }
                reading.set(false);
            });
    }

    pub fn duration(&self) -> Option<f64> {
        self.duration.get()
    }
}
