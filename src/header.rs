use std::collections::HashMap;
use std::io::BufRead;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use quick_xml::Reader;
use quick_xml::events::Event;

use crate::display::{ColorFilterArray, DisplayFunction};
use crate::error::{Result, XisfError};
use crate::fits::FITSKeyword;
use crate::geometry::ImageGeometry;
use crate::property::{Property, PropertyType, PropertyValue};
use crate::types::{
    BlockLocation, ChecksumAlgorithm, ColorSpace, CompressionCodec, DataEncoding, ImageType,
    PixelStorage, SampleFormat,
};

#[derive(Debug, Clone)]
pub struct CompressionInfo {
    pub codec: CompressionCodec,
    pub uncompressed_size: u64,
    pub subblocks: Vec<u64>,
}

#[derive(Debug, Clone)]
pub struct ChecksumInfo {
    pub algorithm: ChecksumAlgorithm,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct Resolution {
    pub horizontal: f64,
    pub vertical: f64,
    pub unit: String,
}

#[derive(Debug, Clone)]
pub struct RgbWorkingSpace {
    pub gamma: f64,
    pub x: [f64; 3],
    pub y: [f64; 3],
    pub luminance: [f64; 3],
}

/// Reference to an external XISF file in a distributed XISF set.
#[derive(Debug, Clone)]
pub struct XisfReference {
    pub href: String,
}

#[derive(Debug, Clone)]
pub struct ImageElement {
    pub geometry: ImageGeometry,
    pub sample_format: SampleFormat,
    pub color_space: ColorSpace,
    pub pixel_storage: PixelStorage,
    pub image_type: Option<ImageType>,
    pub bounds: Option<(f64, f64)>,
    pub location: BlockLocation,
    pub compression: Option<CompressionInfo>,
    pub checksum: Option<ChecksumInfo>,
    pub properties: Vec<Property>,
    pub fits_keywords: Vec<FITSKeyword>,
    pub thumbnail: Option<Box<ImageElement>>,
    pub resolution: Option<Resolution>,
    pub icc_profile: Option<BlockLocation>,
    pub rgb_working_space: Option<RgbWorkingSpace>,
    /// Display stretch function (7b).
    pub display_function: Option<DisplayFunction>,
    /// Color filter array / Bayer mosaic pattern (7b).
    pub cfa: Option<ColorFilterArray>,
}

#[derive(Debug, Clone)]
pub struct XisfHeader {
    pub images: Vec<ImageElement>,
    pub properties: Vec<Property>,
    pub fits_keywords: Vec<FITSKeyword>,
    /// External file references (distributed XISF, 7a).
    pub references: Vec<XisfReference>,
}

// ---------------------------------------------------------------------------
// Owned event abstraction to avoid buffer borrow issues
// ---------------------------------------------------------------------------

#[derive(Debug)]
enum OwnedEvent {
    Start {
        name: String,
        attrs: HashMap<String, String>,
    },
    Empty {
        name: String,
        attrs: HashMap<String, String>,
    },
    Text(String),
    CData(String),
    End(String),
    Eof,
    Other,
}

fn next_event<R: BufRead>(reader: &mut Reader<R>, buf: &mut Vec<u8>) -> Result<OwnedEvent> {
    buf.clear();
    Ok(match reader.read_event_into(buf)? {
        Event::Start(e) => OwnedEvent::Start {
            name: qname_to_local(e.name().as_ref())?,
            attrs: collect_attrs(e.attributes())?,
        },
        Event::Empty(e) => OwnedEvent::Empty {
            name: qname_to_local(e.name().as_ref())?,
            attrs: collect_attrs(e.attributes())?,
        },
        Event::Text(t) => {
            let s = t.unescape()?.into_owned();
            OwnedEvent::Text(s)
        }
        Event::CData(c) => {
            let s = std::str::from_utf8(c.as_ref())
                .map_err(|_| XisfError::InvalidHeader("invalid UTF-8 in CDATA".to_string()))?
                .to_string();
            OwnedEvent::CData(s)
        }
        Event::End(e) => OwnedEvent::End(qname_to_local(e.name().as_ref())?),
        Event::Eof => OwnedEvent::Eof,
        _ => OwnedEvent::Other,
    })
}

fn qname_to_local(raw: &[u8]) -> Result<String> {
    let s = std::str::from_utf8(raw)
        .map_err(|_| XisfError::InvalidHeader("invalid UTF-8 in element name".to_string()))?;
    Ok(s.split_once(':')
        .map(|(_, local)| local)
        .unwrap_or(s)
        .to_string())
}

fn collect_attrs<'a>(
    iter: quick_xml::events::attributes::Attributes<'a>,
) -> Result<HashMap<String, String>> {
    let mut map = HashMap::new();
    for attr_result in iter {
        let attr =
            attr_result.map_err(|e| XisfError::InvalidHeader(format!("attribute error: {e}")))?;
        let key = std::str::from_utf8(attr.key.as_ref())
            .map_err(|_| XisfError::InvalidHeader("invalid UTF-8 in attr name".to_string()))?
            .to_string();
        let value = attr
            .unescape_value()
            .map_err(|e| XisfError::InvalidHeader(format!("attr unescape error: {e}")))?
            .into_owned();
        map.insert(key, value);
    }
    Ok(map)
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

pub fn parse_header(xml: &[u8]) -> Result<XisfHeader> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);

    let mut header = XisfHeader {
        images: vec![],
        properties: vec![],
        fits_keywords: vec![],
        references: vec![],
    };
    let mut buf = Vec::new();

    loop {
        match next_event(&mut reader, &mut buf)? {
            OwnedEvent::Start { name, attrs } => match name.as_str() {
                "Image" => {
                    let img = parse_image_element(&mut reader, &mut buf, attrs, false)?;
                    header.images.push(img);
                }
                "Property" => {
                    let text = read_text_until_end(&mut reader, &mut buf, "Property")?;
                    if let Some(p) = build_property(attrs, Some(&text))? {
                        header.properties.push(p);
                    }
                }
                "Reference" => {
                    if let Some(href) = attrs.get("href").cloned() {
                        header.references.push(XisfReference { href });
                    }
                    skip_to_end(&mut reader, &mut buf, "Reference")?;
                }
                _ => {}
            },
            OwnedEvent::Empty { name, attrs } => match name.as_str() {
                "Image" => {
                    let img = parse_image_element(&mut reader, &mut buf, attrs, true)?;
                    header.images.push(img);
                }
                "Property" => {
                    if let Some(p) = build_property(attrs, None)? {
                        header.properties.push(p);
                    }
                }
                "FITSKeyword" => {
                    header.fits_keywords.push(build_fits_keyword(attrs)?);
                }
                "Reference" => {
                    if let Some(href) = attrs.get("href").cloned() {
                        header.references.push(XisfReference { href });
                    }
                }
                _ => {}
            },
            OwnedEvent::Eof => break,
            _ => {}
        }
    }

    Ok(header)
}

// ---------------------------------------------------------------------------
// Image element parsing
// ---------------------------------------------------------------------------

fn parse_image_element<R: BufRead>(
    reader: &mut Reader<R>,
    buf: &mut Vec<u8>,
    attrs: HashMap<String, String>,
    is_empty: bool,
) -> Result<ImageElement> {
    let geometry = attrs
        .get("geometry")
        .ok_or_else(|| XisfError::InvalidHeader("Image missing geometry attribute".to_string()))
        .and_then(|s| ImageGeometry::from_xisf_str(s))?;

    let sample_format = attrs
        .get("sampleFormat")
        .ok_or_else(|| XisfError::InvalidHeader("Image missing sampleFormat attribute".to_string()))
        .and_then(|s| SampleFormat::from_xisf_str(s))?;

    let color_space = attrs
        .get("colorSpace")
        .map(|s| ColorSpace::from_xisf_str(s))
        .transpose()?
        .unwrap_or(ColorSpace::Gray);

    let pixel_storage = attrs
        .get("pixelStorage")
        .map(|s| PixelStorage::from_xisf_str(s))
        .transpose()?
        .unwrap_or_default();

    let image_type = attrs
        .get("imageType")
        .map(|s| ImageType::from_xisf_str(s))
        .transpose()?;

    let bounds = attrs.get("bounds").map(|s| parse_bounds(s)).transpose()?;

    let location_str = attrs
        .get("location")
        .ok_or_else(|| XisfError::InvalidHeader("Image missing location attribute".to_string()))?;
    let (mut location, inline_encoding) = parse_location_attr(location_str)?;

    let compression = attrs
        .get("compression")
        .map(|s| parse_compression(s))
        .transpose()?;

    let checksum = attrs
        .get("checksum")
        .map(|s| parse_checksum(s))
        .transpose()?;

    if is_empty {
        return Ok(ImageElement {
            geometry,
            sample_format,
            color_space,
            pixel_storage,
            image_type,
            bounds,
            location,
            compression,
            checksum,
            properties: vec![],
            fits_keywords: vec![],
            thumbnail: None,
            resolution: None,
            icc_profile: None,
            rgb_working_space: None,
            display_function: None,
            cfa: None,
        });
    }

    let mut properties = Vec::new();
    let mut fits_keywords = Vec::new();
    let mut thumbnail: Option<Box<ImageElement>> = None;
    let mut resolution = None;
    let mut display_function: Option<DisplayFunction> = None;
    let mut cfa: Option<ColorFilterArray> = None;
    let mut inline_text = String::new();
    let mut embedded_data: Option<Vec<u8>> = None;

    loop {
        match next_event(reader, buf)? {
            OwnedEvent::End(n) if n == "Image" => break,
            OwnedEvent::Eof => {
                return Err(XisfError::InvalidHeader(
                    "unexpected EOF inside Image".to_string(),
                ));
            }
            OwnedEvent::Text(t) => inline_text.push_str(&t),
            OwnedEvent::CData(t) => inline_text.push_str(&t),

            OwnedEvent::Empty { name, attrs } => match name.as_str() {
                "FITSKeyword" => fits_keywords.push(build_fits_keyword(attrs)?),
                "Property" => {
                    if let Some(p) = build_property(attrs, None)? {
                        properties.push(p);
                    }
                }
                "Resolution" => resolution = Some(parse_resolution(attrs)?),
                "DisplayFunction" => display_function = Some(DisplayFunction::from_attrs(&attrs)),
                "ColorFilterArray" => cfa = Some(ColorFilterArray::from_attrs(&attrs)),
                _ => {}
            },

            OwnedEvent::Start { name, attrs } => match name.as_str() {
                "Property" => {
                    let text = read_text_until_end(reader, buf, "Property")?;
                    if let Some(p) = build_property(attrs, Some(&text))? {
                        properties.push(p);
                    }
                }
                "Thumbnail" => {
                    let thumb = parse_image_element(reader, buf, attrs, false)?;
                    thumbnail = Some(Box::new(thumb));
                }
                "Data" => {
                    let enc_str = attrs
                        .get("encoding")
                        .map(|s| s.as_str())
                        .unwrap_or("base64");
                    let encoding = DataEncoding::from_xisf_str(enc_str)?;
                    let text = read_text_until_end(reader, buf, "Data")?;
                    embedded_data = Some(decode_data(text.trim(), encoding)?);
                }
                "FITSKeyword" => {
                    fits_keywords.push(build_fits_keyword(attrs)?);
                    skip_to_end(reader, buf, "FITSKeyword")?;
                }
                "DisplayFunction" => {
                    display_function = Some(DisplayFunction::from_attrs(&attrs));
                    skip_to_end(reader, buf, "DisplayFunction")?;
                }
                "ColorFilterArray" => {
                    cfa = Some(ColorFilterArray::from_attrs(&attrs));
                    skip_to_end(reader, buf, "ColorFilterArray")?;
                }
                _ => skip_to_end(reader, buf, &name.clone())?,
            },

            _ => {}
        }
    }

    // Resolve inline or embedded data into location
    if let Some(encoding) = inline_encoding {
        let decoded = decode_data(inline_text.trim(), encoding)?;
        location = BlockLocation::Inline(decoded);
    } else if let Some(data) = embedded_data {
        location = BlockLocation::Inline(data);
    }

    Ok(ImageElement {
        geometry,
        sample_format,
        color_space,
        pixel_storage,
        image_type,
        bounds,
        location,
        compression,
        checksum,
        properties,
        fits_keywords,
        thumbnail,
        resolution,
        icc_profile: None,
        rgb_working_space: None,
        display_function,
        cfa,
    })
}

// ---------------------------------------------------------------------------
// Attribute parsers
// ---------------------------------------------------------------------------

fn parse_location_attr(s: &str) -> Result<(BlockLocation, Option<DataEncoding>)> {
    if s == "embedded" {
        return Ok((BlockLocation::Embedded, None));
    }
    if let Some(rest) = s.strip_prefix("attachment:") {
        let (off_str, sz_str) = rest
            .split_once(':')
            .ok_or_else(|| XisfError::InvalidHeader(format!("invalid attachment location: {s}")))?;
        let offset = off_str
            .parse::<u64>()
            .map_err(|_| XisfError::InvalidHeader(format!("invalid attachment offset in: {s}")))?;
        let size = sz_str
            .parse::<u64>()
            .map_err(|_| XisfError::InvalidHeader(format!("invalid attachment size in: {s}")))?;
        return Ok((BlockLocation::Attachment { offset, size }, None));
    }
    if let Some(enc_str) = s.strip_prefix("inline:") {
        let encoding = DataEncoding::from_xisf_str(enc_str)?;
        return Ok((BlockLocation::Inline(Vec::new()), Some(encoding)));
    }
    if let Some(rest) = s.strip_prefix("url(") {
        let url = rest.trim_end_matches(')').to_string();
        return Ok((BlockLocation::Url(url), None));
    }
    if let Some(rest) = s.strip_prefix("path(") {
        let path = rest.trim_end_matches(')').to_string();
        return Ok((BlockLocation::Path(path), None));
    }
    Err(XisfError::InvalidHeader(format!(
        "unrecognised location: {s}"
    )))
}

fn parse_compression(s: &str) -> Result<CompressionInfo> {
    let parts: Vec<&str> = s.split(':').collect();
    let codec_name = parts.first().copied().unwrap_or("");

    if codec_name.ends_with("+sh") {
        // Format: codec+sh:uncompressed_size:item_size
        if parts.len() < 3 {
            return Err(XisfError::UnsupportedCompression(s.to_string()));
        }
        let uncompressed_size = parts[1].parse::<u64>().map_err(|_| {
            XisfError::UnsupportedCompression(format!("bad uncompressed size in: {s}"))
        })?;
        let item_size = parts[2]
            .parse::<u32>()
            .map_err(|_| XisfError::UnsupportedCompression(format!("bad item size in: {s}")))?;
        let codec = match codec_name {
            "zlib+sh" => CompressionCodec::ZlibSh { item_size },
            "lz4+sh" => CompressionCodec::Lz4Sh { item_size },
            "lz4hc+sh" => CompressionCodec::Lz4HcSh { item_size },
            other => return Err(XisfError::UnsupportedCompression(other.to_string())),
        };
        let subblocks = parse_subblock_sizes(&parts[3..])?;
        Ok(CompressionInfo {
            codec,
            uncompressed_size,
            subblocks,
        })
    } else {
        // Format: codec:uncompressed_size[:subblock_sizes...]
        if parts.len() < 2 {
            return Err(XisfError::UnsupportedCompression(s.to_string()));
        }
        let codec = match codec_name {
            "zlib" => CompressionCodec::Zlib,
            "lz4" => CompressionCodec::Lz4,
            "lz4hc" => CompressionCodec::Lz4Hc,
            other => return Err(XisfError::UnsupportedCompression(other.to_string())),
        };
        let uncompressed_size = parts[1].parse::<u64>().map_err(|_| {
            XisfError::UnsupportedCompression(format!("bad uncompressed size in: {s}"))
        })?;
        let subblocks = parse_subblock_sizes(&parts[2..])?;
        Ok(CompressionInfo {
            codec,
            uncompressed_size,
            subblocks,
        })
    }
}

fn parse_subblock_sizes(parts: &[&str]) -> Result<Vec<u64>> {
    parts
        .iter()
        .map(|s| {
            s.parse::<u64>()
                .map_err(|_| XisfError::UnsupportedCompression(format!("bad subblock size: {s}")))
        })
        .collect()
}

fn parse_checksum(s: &str) -> Result<ChecksumInfo> {
    let (algo_str, digest) = s
        .split_once(':')
        .ok_or_else(|| XisfError::InvalidHeader(format!("invalid checksum attribute: {s}")))?;
    let algorithm = ChecksumAlgorithm::from_xisf_str(algo_str)?;
    Ok(ChecksumInfo {
        algorithm,
        value: digest.to_string(),
    })
}

fn parse_bounds(s: &str) -> Result<(f64, f64)> {
    let (lo, hi) = s
        .split_once(':')
        .ok_or_else(|| XisfError::InvalidHeader(format!("invalid bounds attribute: {s}")))?;
    let lo = lo
        .parse::<f64>()
        .map_err(|_| XisfError::InvalidHeader(format!("invalid bounds lower: {s}")))?;
    let hi = hi
        .parse::<f64>()
        .map_err(|_| XisfError::InvalidHeader(format!("invalid bounds upper: {s}")))?;
    Ok((lo, hi))
}

fn parse_resolution(attrs: HashMap<String, String>) -> Result<Resolution> {
    let horizontal = attrs
        .get("horizontal")
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(72.0);
    let vertical = attrs
        .get("vertical")
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(72.0);
    let unit = attrs
        .get("unit")
        .cloned()
        .unwrap_or_else(|| "inch".to_string());
    Ok(Resolution {
        horizontal,
        vertical,
        unit,
    })
}

// ---------------------------------------------------------------------------
// Property parsing
// ---------------------------------------------------------------------------

fn build_property(attrs: HashMap<String, String>, text: Option<&str>) -> Result<Option<Property>> {
    let id = match attrs.get("id") {
        Some(s) => s.clone(),
        None => return Ok(None),
    };
    let type_str = match attrs.get("type") {
        Some(s) => s.clone(),
        None => return Ok(None),
    };
    let type_ = PropertyType::from_xisf_str(&type_str)?;

    let value_attr = attrs.get("value").map(|s| s.as_str());

    let value = match type_ {
        PropertyType::Boolean => {
            let v = value_attr.unwrap_or("0");
            PropertyValue::Boolean(v == "1" || v.eq_ignore_ascii_case("true"))
        }
        PropertyType::Int8 => PropertyValue::Int8(parse_value(value_attr, &id)?),
        PropertyType::Int16 => PropertyValue::Int16(parse_value(value_attr, &id)?),
        PropertyType::Int32 => PropertyValue::Int32(parse_value(value_attr, &id)?),
        PropertyType::Int64 => PropertyValue::Int64(parse_value(value_attr, &id)?),
        PropertyType::UInt8 => PropertyValue::UInt8(parse_value(value_attr, &id)?),
        PropertyType::UInt16 => PropertyValue::UInt16(parse_value(value_attr, &id)?),
        PropertyType::UInt32 => PropertyValue::UInt32(parse_value(value_attr, &id)?),
        PropertyType::UInt64 => PropertyValue::UInt64(parse_value(value_attr, &id)?),
        PropertyType::Float32 => PropertyValue::Float32(parse_value(value_attr, &id)?),
        PropertyType::Float64 => PropertyValue::Float64(parse_value(value_attr, &id)?),
        PropertyType::String => {
            let s = text
                .filter(|t| !t.is_empty())
                .or(value_attr)
                .unwrap_or("")
                .to_string();
            PropertyValue::String(s)
        }
        PropertyType::TimePoint => PropertyValue::TimePoint(value_attr.unwrap_or("").to_string()),
        // Vector/matrix types are not yet parsed from XML (require binary blocks)
        _ => return Ok(None),
    };

    Ok(Some(Property {
        id,
        type_,
        value,
        comment: attrs.get("comment").cloned(),
        format: attrs.get("format").cloned(),
    }))
}

fn parse_value<T>(value_attr: Option<&str>, id: &str) -> Result<T>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    let s =
        value_attr.ok_or_else(|| XisfError::InvalidProperty(format!("missing value for {id}")))?;
    s.parse::<T>()
        .map_err(|e| XisfError::InvalidProperty(format!("invalid value for {id}: {e}")))
}

// ---------------------------------------------------------------------------
// FITS keyword
// ---------------------------------------------------------------------------

fn build_fits_keyword(attrs: HashMap<String, String>) -> Result<FITSKeyword> {
    Ok(FITSKeyword {
        name: attrs.get("name").cloned().unwrap_or_default(),
        value: attrs.get("value").cloned().unwrap_or_default(),
        comment: attrs.get("comment").cloned().unwrap_or_default(),
    })
}

// ---------------------------------------------------------------------------
// Data decoding
// ---------------------------------------------------------------------------

fn decode_data(text: &str, encoding: DataEncoding) -> Result<Vec<u8>> {
    let cleaned: String = text.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    match encoding {
        DataEncoding::Base64 => BASE64_STANDARD
            .decode(cleaned.as_bytes())
            .map_err(|e| XisfError::DataBlock(format!("base64 decode: {e}"))),
        DataEncoding::Hex => {
            if cleaned.len() % 2 != 0 {
                return Err(XisfError::DataBlock(
                    "hex string has odd length".to_string(),
                ));
            }
            (0..cleaned.len())
                .step_by(2)
                .map(|i| {
                    u8::from_str_radix(&cleaned[i..i + 2], 16)
                        .map_err(|e| XisfError::DataBlock(format!("hex decode at {i}: {e}")))
                })
                .collect()
        }
    }
}

// ---------------------------------------------------------------------------
// Reader helpers
// ---------------------------------------------------------------------------

fn read_text_until_end<R: BufRead>(
    reader: &mut Reader<R>,
    buf: &mut Vec<u8>,
    tag: &str,
) -> Result<String> {
    let mut text = String::new();
    loop {
        match next_event(reader, buf)? {
            OwnedEvent::Text(t) | OwnedEvent::CData(t) => text.push_str(&t),
            OwnedEvent::End(n) if n == tag => break,
            OwnedEvent::Eof => {
                return Err(XisfError::InvalidHeader(format!(
                    "unexpected EOF inside <{tag}>"
                )));
            }
            _ => {}
        }
    }
    Ok(text)
}

fn skip_to_end<R: BufRead>(reader: &mut Reader<R>, buf: &mut Vec<u8>, tag: &str) -> Result<()> {
    let mut depth = 1usize;
    loop {
        match next_event(reader, buf)? {
            OwnedEvent::Start { name, .. } if name == tag => depth += 1,
            OwnedEvent::End(n) if n == tag => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            OwnedEvent::Eof => {
                return Err(XisfError::InvalidHeader(format!(
                    "unexpected EOF while skipping <{tag}>"
                )));
            }
            _ => {}
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// XML writing
// ---------------------------------------------------------------------------

pub fn write_header(header: &XisfHeader) -> Result<Vec<u8>> {
    let mut out = String::new();
    out.push_str(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    out.push_str(r#"<xisf version="1.0" xmlns="http://www.pixinsight.com/xisf">"#);
    for image in &header.images {
        write_image_element(&mut out, image);
    }
    for prop in &header.properties {
        write_property_element(&mut out, prop);
    }
    for kw in &header.fits_keywords {
        write_fits_kw_element(&mut out, kw);
    }
    out.push_str("</xisf>");
    Ok(out.into_bytes())
}

fn xml_escape_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn xml_escape_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn write_image_element(out: &mut String, img: &ImageElement) {
    out.push_str("<Image");
    out.push_str(&format!(" geometry=\"{}\"", img.geometry.to_xisf_string()));
    out.push_str(&format!(
        " sampleFormat=\"{}\"",
        img.sample_format.as_xisf_str()
    ));
    out.push_str(&format!(
        " colorSpace=\"{}\"",
        img.color_space.as_xisf_str()
    ));
    if img.pixel_storage != PixelStorage::Planar {
        out.push_str(&format!(
            " pixelStorage=\"{}\"",
            img.pixel_storage.as_xisf_str()
        ));
    }
    if let Some(it) = img.image_type {
        out.push_str(&format!(" imageType=\"{}\"", it.as_xisf_str()));
    }
    if let Some((lo, hi)) = img.bounds {
        out.push_str(&format!(" bounds=\"{lo}:{hi}\""));
    }
    let (location_attr, inline_data) = location_to_attr(&img.location);
    out.push_str(&format!(" location=\"{location_attr}\""));
    if let Some(comp) = &img.compression {
        out.push_str(&format!(" compression=\"{}\"", compression_attr_str(comp)));
    }
    if let Some(cs) = &img.checksum {
        out.push_str(&format!(
            " checksum=\"{}:{}\"",
            cs.algorithm.as_xisf_str(),
            cs.value
        ));
    }
    let has_children =
        !img.properties.is_empty() || !img.fits_keywords.is_empty() || inline_data.is_some();
    if !has_children {
        out.push_str("/>");
    } else {
        out.push('>');
        if let Some(data) = inline_data {
            out.push_str(&data);
        }
        for prop in &img.properties {
            write_property_element(out, prop);
        }
        for kw in &img.fits_keywords {
            write_fits_kw_element(out, kw);
        }
        out.push_str("</Image>");
    }
}

fn location_to_attr(loc: &BlockLocation) -> (String, Option<String>) {
    match loc {
        BlockLocation::Attachment { offset, size } => (format!("attachment:{offset}:{size}"), None),
        BlockLocation::Inline(data) => {
            use base64::Engine;
            let encoded = base64::engine::general_purpose::STANDARD.encode(data);
            ("inline:base64".to_string(), Some(encoded))
        }
        BlockLocation::Embedded => ("embedded".to_string(), None),
        BlockLocation::Url(u) => (format!("url({u})"), None),
        BlockLocation::Path(p) => (format!("path({p})"), None),
    }
}

fn compression_attr_str(comp: &CompressionInfo) -> String {
    let (codec_name, item_size) = match &comp.codec {
        CompressionCodec::Zlib => ("zlib", None),
        CompressionCodec::ZlibSh { item_size } => ("zlib+sh", Some(*item_size)),
        CompressionCodec::Lz4 => ("lz4", None),
        CompressionCodec::Lz4Sh { item_size } => ("lz4+sh", Some(*item_size)),
        CompressionCodec::Lz4Hc => ("lz4hc", None),
        CompressionCodec::Lz4HcSh { item_size } => ("lz4hc+sh", Some(*item_size)),
    };
    let mut s = format!("{codec_name}:{}", comp.uncompressed_size);
    if let Some(is) = item_size {
        s.push_str(&format!(":{is}"));
    }
    for sb in &comp.subblocks {
        s.push_str(&format!(":{sb}"));
    }
    s
}

fn write_property_element(out: &mut String, prop: &Property) {
    use crate::property::PropertyValue;

    let type_str = prop.type_.as_xisf_str();
    let id_esc = xml_escape_attr(&prop.id);

    if matches!(prop.type_, crate::property::PropertyType::String) {
        let text = match &prop.value {
            PropertyValue::String(s) => xml_escape_text(s),
            _ => String::new(),
        };
        out.push_str(&format!("<Property id=\"{id_esc}\" type=\"{type_str}\""));
        if let Some(comment) = &prop.comment {
            out.push_str(&format!(" comment=\"{}\"", xml_escape_attr(comment)));
        }
        out.push_str(&format!(">{text}</Property>"));
        return;
    }

    let value_str = match &prop.value {
        PropertyValue::Boolean(b) => Some(if *b { "1" } else { "0" }.to_string()),
        PropertyValue::Int8(v) => Some(v.to_string()),
        PropertyValue::Int16(v) => Some(v.to_string()),
        PropertyValue::Int32(v) => Some(v.to_string()),
        PropertyValue::Int64(v) => Some(v.to_string()),
        PropertyValue::UInt8(v) => Some(v.to_string()),
        PropertyValue::UInt16(v) => Some(v.to_string()),
        PropertyValue::UInt32(v) => Some(v.to_string()),
        PropertyValue::UInt64(v) => Some(v.to_string()),
        PropertyValue::Float32(v) => Some(v.to_string()),
        PropertyValue::Float64(v) => Some(v.to_string()),
        PropertyValue::TimePoint(s) => Some(xml_escape_attr(s)),
        _ => None,
    };

    if let Some(vs) = value_str {
        out.push_str(&format!(
            "<Property id=\"{id_esc}\" type=\"{type_str}\" value=\"{vs}\""
        ));
        if let Some(comment) = &prop.comment {
            out.push_str(&format!(" comment=\"{}\"", xml_escape_attr(comment)));
        }
        out.push_str("/>");
    }
}

fn write_fits_kw_element(out: &mut String, kw: &FITSKeyword) {
    out.push_str(&format!(
        "<FITSKeyword name=\"{}\" value=\"{}\" comment=\"{}\"/>",
        xml_escape_attr(&kw.name),
        xml_escape_attr(&kw.value),
        xml_escape_attr(&kw.comment),
    ));
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BlockLocation, CompressionCodec};

    fn wrap_xisf(inner: &str) -> Vec<u8> {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><xisf version="1.0" xmlns="http://www.pixinsight.com/xisf">{inner}</xisf>"#
        )
        .into_bytes()
    }

    #[test]
    fn parse_single_image_attachment() {
        let xml = wrap_xisf(
            r#"<Image geometry="960:540:3" sampleFormat="Float32" colorSpace="RGB" location="attachment:4096:6220800"/>"#,
        );
        let header = parse_header(&xml).unwrap();
        assert_eq!(header.images.len(), 1);
        let img = &header.images[0];
        assert_eq!(img.geometry.width, 960);
        assert_eq!(img.geometry.height, 540);
        assert_eq!(img.geometry.channel_count, 3);
        assert_eq!(img.sample_format, SampleFormat::Float32);
        assert_eq!(img.color_space, ColorSpace::RGB);
        assert_eq!(
            img.location,
            BlockLocation::Attachment {
                offset: 4096,
                size: 6220800
            }
        );
    }

    #[test]
    fn parse_multiple_images() {
        let xml = wrap_xisf(concat!(
            r#"<Image geometry="100:100:1" sampleFormat="UInt16" colorSpace="Gray" location="attachment:4096:20000"/>"#,
            r#"<Image geometry="50:50:3" sampleFormat="Float32" colorSpace="RGB" location="attachment:24096:30000"/>"#,
        ));
        let header = parse_header(&xml).unwrap();
        assert_eq!(header.images.len(), 2);
        assert_eq!(header.images[0].geometry.width, 100);
        assert_eq!(header.images[1].geometry.width, 50);
    }

    #[test]
    fn parse_inline_base64() {
        // 3 bytes [1, 2, 3] encoded as base64 "AQID"
        let xml = wrap_xisf(
            r#"<Image geometry="1:1:3" sampleFormat="UInt8" colorSpace="RGB" location="inline:base64">AQID</Image>"#,
        );
        let header = parse_header(&xml).unwrap();
        assert_eq!(header.images.len(), 1);
        assert_eq!(
            header.images[0].location,
            BlockLocation::Inline(vec![1, 2, 3])
        );
    }

    #[test]
    fn parse_inline_hex() {
        let xml = wrap_xisf(
            r#"<Image geometry="1:1:3" sampleFormat="UInt8" colorSpace="RGB" location="inline:hex">010203</Image>"#,
        );
        let header = parse_header(&xml).unwrap();
        assert_eq!(
            header.images[0].location,
            BlockLocation::Inline(vec![1, 2, 3])
        );
    }

    #[test]
    fn parse_embedded_data() {
        let xml = wrap_xisf(
            r#"<Image geometry="1:1:3" sampleFormat="UInt8" colorSpace="RGB" location="embedded"><Data encoding="base64">AQID</Data></Image>"#,
        );
        let header = parse_header(&xml).unwrap();
        assert_eq!(
            header.images[0].location,
            BlockLocation::Inline(vec![1, 2, 3])
        );
    }

    #[test]
    fn parse_properties_scalar() {
        let xml = wrap_xisf(concat!(
            r#"<Image geometry="1:1:1" sampleFormat="UInt8" colorSpace="Gray" location="attachment:4096:1">"#,
            r#"<Property id="TestBool" type="Boolean" value="1"/>"#,
            r#"<Property id="TestUInt16" type="UInt16" value="42"/>"#,
            r#"<Property id="TestFloat64" type="Float64" value="3.14"/>"#,
            r#"</Image>"#,
        ));
        let header = parse_header(&xml).unwrap();
        let props = &header.images[0].properties;
        assert_eq!(props.len(), 3);
        assert_eq!(props[0].value, PropertyValue::Boolean(true));
        assert_eq!(props[1].value, PropertyValue::UInt16(42));
        if let PropertyValue::Float64(v) = props[2].value {
            assert!((v - 3.14).abs() < 1e-10);
        } else {
            panic!("expected Float64");
        }
    }

    #[test]
    fn parse_property_string_text_content() {
        let xml = wrap_xisf(concat!(
            r#"<Image geometry="1:1:1" sampleFormat="UInt8" colorSpace="Gray" location="attachment:4096:1">"#,
            r#"<Property id="TestString" type="String">Hello XISF</Property>"#,
            r#"</Image>"#,
        ));
        let header = parse_header(&xml).unwrap();
        assert_eq!(
            header.images[0].properties[0].value,
            PropertyValue::String("Hello XISF".to_string())
        );
    }

    #[test]
    fn parse_fits_keywords() {
        let xml = wrap_xisf(concat!(
            r#"<Image geometry="1:1:1" sampleFormat="UInt8" colorSpace="Gray" location="attachment:4096:1">"#,
            r#"<FITSKeyword name="OBJECT" value="'NGC 1234'" comment="Target object"/>"#,
            r#"<FITSKeyword name="EXPTIME" value="300.0" comment="Exposure time"/>"#,
            r#"</Image>"#,
        ));
        let header = parse_header(&xml).unwrap();
        let kws = &header.images[0].fits_keywords;
        assert_eq!(kws.len(), 2);
        assert_eq!(kws[0].name, "OBJECT");
        assert_eq!(kws[1].name, "EXPTIME");
    }

    #[test]
    fn parse_compression_attribute() {
        let xml = wrap_xisf(
            r#"<Image geometry="100:100:1" sampleFormat="Float32" colorSpace="Gray" location="attachment:4096:40000" compression="zlib:40000"/>"#,
        );
        let header = parse_header(&xml).unwrap();
        let comp = header.images[0].compression.as_ref().unwrap();
        assert_eq!(comp.codec, CompressionCodec::Zlib);
        assert_eq!(comp.uncompressed_size, 40000);
    }

    #[test]
    fn parse_compression_sh_attribute() {
        let xml = wrap_xisf(
            r#"<Image geometry="100:100:1" sampleFormat="Float32" colorSpace="Gray" location="attachment:4096:40000" compression="zlib+sh:40000:4"/>"#,
        );
        let header = parse_header(&xml).unwrap();
        let comp = header.images[0].compression.as_ref().unwrap();
        assert_eq!(comp.codec, CompressionCodec::ZlibSh { item_size: 4 });
        assert_eq!(comp.uncompressed_size, 40000);
    }

    #[test]
    fn parse_checksum_attribute() {
        let xml = wrap_xisf(
            r#"<Image geometry="1:1:1" sampleFormat="UInt8" colorSpace="Gray" location="attachment:4096:1" checksum="sha-256:abcdef01"/>"#,
        );
        let header = parse_header(&xml).unwrap();
        let cs = header.images[0].checksum.as_ref().unwrap();
        assert_eq!(cs.algorithm, ChecksumAlgorithm::Sha256);
        assert_eq!(cs.value, "abcdef01");
    }

    #[test]
    fn error_missing_geometry() {
        let xml = wrap_xisf(
            r#"<Image sampleFormat="Float32" colorSpace="RGB" location="attachment:4096:1"/>"#,
        );
        assert!(parse_header(&xml).is_err());
    }

    #[test]
    fn error_bad_sample_format() {
        let xml = wrap_xisf(
            r#"<Image geometry="100:100:1" sampleFormat="Float16" colorSpace="Gray" location="attachment:4096:1"/>"#,
        );
        assert!(parse_header(&xml).is_err());
    }

    #[test]
    fn parse_top_level_properties_and_keywords() {
        let xml = wrap_xisf(concat!(
            r#"<Image geometry="1:1:1" sampleFormat="UInt8" colorSpace="Gray" location="attachment:4096:1"/>"#,
            r#"<Property id="XISF:Author" type="String">Alice</Property>"#,
            r#"<FITSKeyword name="TELESCOP" value="'MyTel'" comment="Telescope"/>"#,
        ));
        let header = parse_header(&xml).unwrap();
        assert_eq!(header.properties.len(), 1);
        assert_eq!(header.fits_keywords.len(), 1);
        assert_eq!(header.fits_keywords[0].name, "TELESCOP");
    }

    // -- 7a: Reference element --

    #[test]
    fn parse_reference_element() {
        let xml = wrap_xisf(r#"<Reference href="data.xisb"/>"#);
        let header = parse_header(&xml).unwrap();
        assert_eq!(header.references.len(), 1);
        assert_eq!(header.references[0].href, "data.xisb");
    }

    // -- 7b: DisplayFunction and ColorFilterArray --

    #[test]
    fn parse_display_function_single() {
        let xml = wrap_xisf(concat!(
            r#"<Image geometry="1:1:1" sampleFormat="UInt8" colorSpace="Gray" location="attachment:4096:1">"#,
            r#"<DisplayFunction m="0.00001" s="-2.8" h="1" lr="0" hr="1"/>"#,
            r#"</Image>"#,
        ));
        let header = parse_header(&xml).unwrap();
        let df = header.images[0].display_function.as_ref().unwrap();
        assert_eq!(df.channels.len(), 1);
        assert!((df.channels[0].midtones - 0.00001).abs() < 1e-10);
        assert!((df.channels[0].shadows - (-2.8)).abs() < 1e-10);
    }

    #[test]
    fn parse_display_function_multi_channel() {
        let xml = wrap_xisf(concat!(
            r#"<Image geometry="1:1:3" sampleFormat="UInt8" colorSpace="RGB" location="attachment:4096:3">"#,
            r#"<DisplayFunction m="0.001,0.002,0.003" s="0,0,0" h="1,1,1" lr="0,0,0" hr="1,1,1"/>"#,
            r#"</Image>"#,
        ));
        let header = parse_header(&xml).unwrap();
        let df = header.images[0].display_function.as_ref().unwrap();
        assert_eq!(df.channels.len(), 3);
        assert!((df.channels[2].midtones - 0.003).abs() < 1e-10);
    }

    #[test]
    fn parse_color_filter_array() {
        let xml = wrap_xisf(concat!(
            r#"<Image geometry="100:100:1" sampleFormat="UInt16" colorSpace="Gray" location="attachment:4096:20000">"#,
            r#"<ColorFilterArray pattern="RGGB" width="2" height="2" name="Bayer RGGB"/>"#,
            r#"</Image>"#,
        ));
        let header = parse_header(&xml).unwrap();
        let cfa = header.images[0].cfa.as_ref().unwrap();
        assert_eq!(cfa.pattern, "RGGB");
        assert_eq!(cfa.width, 2);
        assert_eq!(cfa.name.as_deref(), Some("Bayer RGGB"));
    }

    #[test]
    fn no_display_function_is_none() {
        let xml = wrap_xisf(
            r#"<Image geometry="1:1:1" sampleFormat="UInt8" colorSpace="Gray" location="attachment:4096:1"/>"#,
        );
        let header = parse_header(&xml).unwrap();
        assert!(header.images[0].display_function.is_none());
        assert!(header.images[0].cfa.is_none());
    }
}
