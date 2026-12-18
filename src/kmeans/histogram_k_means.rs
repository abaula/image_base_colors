use crate::img_utils::{color_point::ColorPoint, histogram::Histogram, rgb_color::RgbColor};
use rand::prelude::*;

// Предполагаем RGBA (4 канала) или RGB (3 канала) — используем массив фиксированной длины на стеке,
// чтобы полностью исключить аллокации Vec внутри каждой точки.
const MAX_DIM: usize = 4;

struct ClusterEntry {
    color: [f32; MAX_DIM],
    weight: f32,
    cluster_number: u32,
}

impl ClusterEntry {
    pub fn new(histogram_point: &ColorPoint, cluster_number: u32) -> Self {
        let mut color = [0.0_f32; MAX_DIM];
        for (i, &val) in histogram_point
            .color
            .to_vec()
            .iter()
            .enumerate()
            .take(MAX_DIM)
        {
            color[i] = val as f32;
        }

        Self {
            color,
            weight: histogram_point.weight,
            cluster_number,
        }
    }
}

/// Calculate cluster centers.
pub fn cluster(
    histogram: &Histogram,
    number_of_clusters: u32,
    max_try_count: u32,
) -> Vec<ColorPoint> {
    let num_clusters = number_of_clusters as usize;
    let dim = RgbColor::dim().min(MAX_DIM);
    let mut cluster_data = init_cluster_data(histogram, num_clusters);

    if cluster_data.is_empty() || num_clusters == 0 {
        return Vec::new();
    }

    // Переиспользуемые буферы: выделяются ОДИН раз за весь вызов `cluster`.
    let mut cluster_centers = vec![[0.0_f32; MAX_DIM]; num_clusters];
    let mut cluster_weights = vec![0.0_f64; num_clusters];
    let mut new_data_clusters = vec![0_u32; cluster_data.len()];
    let mut cluster_counts = vec![0_usize; num_clusters];

    let mut try_counter = 0_u32;

    while try_counter < max_try_count {
        if !calc_cluster_centers(
            &cluster_data,
            &mut cluster_centers,
            &mut cluster_weights,
            dim,
        ) {
            break;
        }

        if !calc_data_clusters(
            &cluster_data,
            &cluster_centers,
            &mut new_data_clusters,
            &mut cluster_counts,
            dim,
        ) {
            break;
        }

        // Обновляем номера кластеров у точек.
        for (entry, &new_cluster) in cluster_data
            .iter_mut()
            .zip(new_data_clusters
            .iter())
        {
            entry.cluster_number = new_cluster;
        }

        try_counter += 1;
    }

    let cluster_shares = calc_cluster_shares(&cluster_data, num_clusters);
    let mut centers = Vec::with_capacity(num_clusters);

    for (cluster_number, center) in cluster_centers
        .iter()
        .enumerate()
    {
        // Передаем срез нужной размерности `dim` в RgbColor::from_f32_vec
        match RgbColor::from_f32_vec(&center[..dim]) {
            Ok(color) => {
                centers.push(ColorPoint::new(color, cluster_shares[cluster_number]));
            }
            Err(err) => {
                println!("Unable to get Rgb color for cluster_number: {cluster_number}. Err: {err}")
            }
        }
    }

    centers
}

fn calc_cluster_centers(
    cluster_data: &[ClusterEntry],
    cluster_centers: &mut [[f32; MAX_DIM]],
    cluster_weights: &mut [f64],
    dim: usize,
) -> bool {
    // Очищаем переиспользуемые буферы без новых аллокаций.
    cluster_weights.fill(0.0);
    let mut accum_centers = vec![[0.0_f64; MAX_DIM]; cluster_centers.len()];

    for entry in cluster_data {
        let idx = entry.cluster_number as usize;
        let weight = entry.weight as f64;
        cluster_weights[idx] += weight;

        for i in 0..dim {
            accum_centers[idx][i] += (entry.color[i] as f64) * weight;
        }
    }

    // Если хотя бы один кластер опустел — прерываем алгоритм.
    if cluster_weights.iter().any(|&w| w == 0.0) {
        return false;
    }

    for (k, center) in cluster_centers
        .iter_mut()
        .enumerate()
    {
        let inv_weight = 1.0 / cluster_weights[k];
        for i in 0..dim {
            center[i] = (accum_centers[k][i] * inv_weight) as f32;
        }
    }

    true
}

fn calc_data_clusters(
    cluster_data: &[ClusterEntry],
    cluster_centers: &[[f32; MAX_DIM]],
    new_data_clusters: &mut [u32],
    cluster_counts: &mut [usize],
    dim: usize,
) -> bool {
    cluster_counts.fill(0);
    let mut changed = false;

    for (i, entry) in cluster_data.iter().enumerate() {
        let new_cluster_number =
            get_nearest_cluster_index(&entry.color, cluster_centers, dim) as u32;

        if new_cluster_number != entry.cluster_number {
            changed = true;
        }

        cluster_counts[new_cluster_number as usize] += 1;
        new_data_clusters[i] = new_cluster_number;
    }

    if !changed || cluster_counts.contains(&0) {
        return false;
    }

    true
}

#[inline]
fn get_nearest_cluster_index(
    point: &[f32; MAX_DIM],
    cluster_centers: &[[f32; MAX_DIM]],
    dim: usize,
) -> usize {
    let mut min_cluster_index = 0;
    let mut min_distance_squared = f32::MAX;

    for (i, center) in cluster_centers
        .iter()
        .enumerate()
    {
        let mut distance_squared = 0.0_f32;
        for d in 0..dim {
            let diff = point[d] - center[d];
            distance_squared += diff * diff;
        }

        if distance_squared < min_distance_squared {
            min_distance_squared = distance_squared;
            min_cluster_index = i;
        }
    }

    min_cluster_index
}

fn init_cluster_data(histogram: &Histogram, number_of_clusters: usize) -> Vec<ClusterEntry> {
    let vec = histogram.to_vec();

    if vec.is_empty() || number_of_clusters == 0 {
        return Vec::new();
    }

    let mut cluster_numbers: Vec<u32> = (0..vec.len())
        .map(|i| (i % number_of_clusters) as u32)
        .collect();

    let mut rng = rand::thread_rng();
    cluster_numbers.shuffle(&mut rng);

    vec.iter()
        .zip(cluster_numbers)
        .map(|(color_point, cluster_number)| ClusterEntry::new(color_point, cluster_number))
        .collect()
}

fn calc_cluster_shares(cluster_data: &[ClusterEntry], number_of_clusters: usize) -> Vec<f32> {
    let mut cluster_shares = vec![0.0_f64; number_of_clusters];
    let mut total_weight = 0.0_f64;

    for entry in cluster_data {
        let weight = entry.weight as f64;
        cluster_shares[entry.cluster_number as usize] += weight;
        total_weight += weight;
    }

    if total_weight == 0.0 {
        return vec![0.0_f32; number_of_clusters];
    }

    let inv_total_weight = 1.0 / total_weight;
    cluster_shares
        .into_iter()
        .map(|w| (w * inv_total_weight) as f32)
        .collect()
}
