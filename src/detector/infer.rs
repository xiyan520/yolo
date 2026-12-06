use super::*;

impl Detector {
    pub fn infer(&mut self, bgra: &[u8]) -> Result<Vec<YoloPrediction>> {
        let pixels = self.img_size * self.img_size;
        if bgra.len() < pixels * 4 {
            anyhow::bail!(
                "input frame is {} bytes, expected {} bytes",
                bgra.len(),
                pixels * 4
            );
        }

        // BGRA -> planar RGB, /255. Channel order matches the original
        // implementation (B from byte 0 goes to the third plane). The three
        // planes are split up front so each write lands in its own contiguous
        // slice instead of a strided offset into one buffer.
        let started = Instant::now();
        {
            let (_, chw) = self.input.extract_raw_tensor_mut();
            let (r, rest) = chw.split_at_mut(pixels);
            let (g, b) = rest.split_at_mut(pixels);
            for i in 0..pixels {
                let p = i * 4;
                r[i] = bgra[p + 2] as f32 * (1.0 / 255.0);
                g[i] = bgra[p + 1] as f32 * (1.0 / 255.0);
                b[i] = bgra[p] as f32 * (1.0 / 255.0);
            }
        }

        let preprocessed = started.elapsed();

        let run_started = Instant::now();
        let output = {
            let inputs = vec![(self.input_name.as_str(), self.input.view())];
            let mut outputs = self.session.run(inputs).context("run inference")?;
            outputs
                .remove(&self.output_name)
                .context("missing model output")?
        };
        let ran = run_started.elapsed();

        let post_started = Instant::now();
        let (shape, data) = output
            .try_extract_raw_tensor::<f32>()
            .context("extract output tensor")?;
        let predictions = super::postprocess::decode_predictions(
            self.layout,
            shape,
            data,
            self.img_size,
            self.conf,
            self.iou,
        )?;
        self.timing = Timing {
            preprocess_ms: preprocessed.as_secs_f32() * 1000.0,
            run_ms: ran.as_secs_f32() * 1000.0,
            postprocess_ms: post_started.elapsed().as_secs_f32() * 1000.0,
        };
        Ok(predictions)
    }
}
