use crate::img_utils::{color_point::ColorPoint, histogram::Histogram, rgb_color::RgbColor};
use rand::prelude::*;
use std::collections::HashMap;

struct ClusterEntry {
    histogram_point: ColorPoint,
    cluster_number: u32,
    weighted_colors: Vec<u32>,
}

impl ClusterEntry {
    pub fn new(histogram_point: &ColorPoint, cluster_number: u32) -> Self {
        Self {
            cluster_number,
            histogram_point: histogram_point.clone(),
            weighted_colors: {
                histogram_point
                    .color
                    .to_vec()
                    .iter()
                    .map(|value| (*value) * histogram_point.weight as u32)
                    .collect::<Vec<_>>()
            },
        }
    }
}

/// Calculate cluster centers.
pub fn cluster(
    histogram: &Histogram,
    number_of_clusters: u32,
    max_try_count: u32,
) -> Vec<ColorPoint> {
    let mut cluster_data = init_cluster_data(histogram, number_of_clusters as usize);

    if cluster_data.is_empty() {
        return Vec::new();
    }

    let mut cluster_centers = allocate_centers(number_of_clusters);
    let mut try_counter: u32 = 0_u32;

    while try_counter < max_try_count {
        match calc_cluster_centers(&cluster_data, number_of_clusters) {
            Some(new_cluster_centers) => {
                cluster_centers = new_cluster_centers;
            }
            None => break,
        }

        match calc_data_clusters(&cluster_data, &cluster_centers) {
            Some(data_clusters) => {
                // update cluster numbers.
                cluster_data.iter_mut().enumerate().for_each(|(i, entry)| {
                    entry.cluster_number = data_clusters[i];
                })
            }
            None => break,
        }

        try_counter += 1;
    }

    let cluster_shares = calc_cluster_shares(&cluster_data, number_of_clusters as usize);
    let mut centers: Vec<ColorPoint> = Vec::with_capacity(number_of_clusters as usize);

    for (cluster_number, center) in cluster_centers.iter().enumerate() {
        match RgbColor::from_f32_vec(center) {
            Ok(color) => {
                centers.push(ColorPoint::new(color, cluster_shares[cluster_number]));
            }
            Err(err) => println!(
                "Unable to get Rgb color for cluster_number: {cluster_number}. Err: {err}"
            ),
        }
    }

    centers
}

fn calc_cluster_centers(
    cluster_data: &[ClusterEntry],
    number_of_clusters: u32,
) -> Option<Vec<Vec<f32>>> {
    // Sum cluster weights.
    // And accumulate cluster centers sum.
    let mut cluster_weights = HashMap::new();
    let mut cluster_centers = allocate_centers(number_of_clusters);

    cluster_data.iter().for_each(|cluster_entry| {
        let cluster_number = &cluster_entry.cluster_number;

        // Sum cluster weights.
        let cluster_weight = cluster_weights.entry(cluster_number).or_insert(0_f32);
        *cluster_weight += &cluster_entry.histogram_point.weight;

        // Accumulate cluster centers sum.
        let cluster_center = &mut cluster_centers[*cluster_number as usize];
        cluster_center
            .iter_mut()
            .enumerate()
            .for_each(|(i, center)| {
                *center += cluster_entry.weighted_colors[i] as f32;
            });
    });

    // Mean cluster centers.
    cluster_centers
        .iter_mut()
        .enumerate()
        .for_each(|(cluster_number, cluster_center)| {
            if let Some(cluster_weight) = cluster_weights.get(&(cluster_number as u32)) {
                {
                    cluster_center.iter_mut().for_each(|center| {
                        *center /= cluster_weight;
                    });
                }
            }
        });

    Some(cluster_centers)
}

fn calc_data_clusters(
    cluster_data: &[ClusterEntry],
    cluster_centers: &[Vec<f32>],
) -> Option<Vec<u32>> {
    let mut new_data_clusters = Vec::with_capacity(cluster_data.len());
    let mut changed = false;
    let mut cluster_counts = vec![0usize; cluster_centers.len()];

    for entry in cluster_data {
        let point_vec = entry.histogram_point.color.to_f32_vec();
        let new_cluster_number = get_nearest_cluster_index(&point_vec, cluster_centers) as u32;

        if new_cluster_number != entry.cluster_number {
            changed = true;
        }
        cluster_counts[new_cluster_number as usize] += 1;
        new_data_clusters.push(new_cluster_number);
    }

    if !changed || cluster_counts.contains(&0) {
        return None;
    }

    Some(new_data_clusters)
}

fn get_nearest_cluster_index(point: &[f32], cluster_centers: &[Vec<f32>]) -> usize {
    let mut min_cluster_index = 0;
    let mut min_distance_squared = f32::MAX;

    for (i, center) in cluster_centers.iter().enumerate() {
        let distance_squared: f32 = point
            .iter()
            .zip(center.iter())
            .map(|(p, c)| {
                let diff = p - c;
                diff * diff
            })
            .sum();

        if distance_squared < min_distance_squared {
            min_distance_squared = distance_squared;
            min_cluster_index = i;
        }
    }

    min_cluster_index
}

fn allocate_centers(num_clusters: u32) -> Vec<Vec<f32>> {
    let num_dimentions = RgbColor::dim();
    vec![vec![0_f32; num_dimentions]; num_clusters as usize]
}

fn init_cluster_data(histogram: &Histogram, number_of_clusters: usize) -> Vec<ClusterEntry> {
    let vec = histogram.to_vec();

    if vec.is_empty()  || number_of_clusters == 0 {
        return Vec::new();
    }

    // 1. Create an evenly distributed list of cluster indices: 0, 1, ..., K-1, 0, 1...
    let mut cluster_numbers: Vec<u32> = (0..vec.len())
        .map(|i| (i % number_of_clusters) as u32)
        .collect();

    // 2. Shuffle the indices using a built-in method from `rand::prelude::*`
    let mut rng = rand::thread_rng();
    cluster_numbers.shuffle(&mut rng);

    // 3. Assemble the final ClusterEntry objects
    vec.iter()
        .zip(cluster_numbers)
        .map(|(color_point, cluster_number)| ClusterEntry::new(color_point, cluster_number))
        .collect()
}

fn calc_cluster_shares(cluster_data: &[ClusterEntry], number_of_clusters: usize) -> Vec<f32> {
    let mut cluster_shares = vec![0.0_f64; number_of_clusters];
    let mut total_weight = 0.0_f64;

    for entry in cluster_data {
        let weight = entry.histogram_point.weight as f64;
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

