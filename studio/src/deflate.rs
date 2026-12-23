//! One ordinary raw DEFLATE stream per ZIP member, even with multiple workers.
use crate::parallel;
use flate2::{Compress, Compression, FlushCompress, Status};
use rayon::prelude::*;

const WINDOW: usize = 32 * 1024;
const BLOCK: usize = 128 * 1024;
type Result<T> = std::result::Result<T, &'static str>;

fn block(data: &[u8], history: &[u8], last: bool, level: u32) -> Result<Vec<u8>> {
    let mut encoder = Compress::new(Compression::new(level), false);
    if !history.is_empty() {
        // The decoder already has these bytes from the previous block.
        // No external dictionary, zlib header or per-block trailer.
        encoder
            .set_dictionary(history)
            .map_err(|_| "DEFLATE history failed")?;
    }
    let mut output = Vec::with_capacity(data.len() + data.len() / 8 + 4096);
    let flush = if last {
        FlushCompress::Finish
    } else {
        FlushCompress::Sync
    };
    let before = encoder.total_in();
    let status = encoder
        .compress_vec(data, &mut output, flush)
        .map_err(|_| "DEFLATE failed")?;
    let complete = if last {
        status == Status::StreamEnd
    } else {
        // Sync leaves a byte-aligned non-final block, ready for concatenation.
        status == Status::Ok && output.ends_with(&[0, 0, 255, 255])
    };
    if !complete
        || encoder.total_in() - before != data.len() as u64
        || output.len() == output.capacity()
    {
        return Err("Incomplete DEFLATE stream");
    }
    Ok(output)
}

pub fn compress(data: &[u8], level: u32) -> Result<Vec<u8>> {
    if !(1..=9).contains(&level) {
        return Err("Invalid compression level");
    }
    let Some(pool) = parallel::pool(data.len(), BLOCK * 2) else {
        return block(data, &[], true, level);
    };
    let chunks: Result<Vec<_>> = pool.install(|| {
        data.par_chunks(BLOCK)
            .enumerate()
            .map(|(i, chunk)| {
                let start = i * BLOCK;
                let history = &data[start.saturating_sub(WINDOW)..start];
                block(chunk, history, start + chunk.len() == data.len(), level)
            })
            .collect()
    });
    Ok(chunks?.concat())
}
