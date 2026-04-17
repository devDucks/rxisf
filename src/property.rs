use crate::error::{Result, XisfError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyType {
    Boolean,
    Int8,
    Int16,
    Int32,
    Int64,
    UInt8,
    UInt16,
    UInt32,
    UInt64,
    Float32,
    Float64,
    Complex32,
    Complex64,
    String,
    TimePoint,
    I8Vector,
    I16Vector,
    I32Vector,
    I64Vector,
    UI8Vector,
    UI16Vector,
    UI32Vector,
    UI64Vector,
    F32Vector,
    F64Vector,
    C32Vector,
    C64Vector,
    I8Matrix,
    I16Matrix,
    I32Matrix,
    I64Matrix,
    UI8Matrix,
    UI16Matrix,
    UI32Matrix,
    UI64Matrix,
    F32Matrix,
    F64Matrix,
    C32Matrix,
    C64Matrix,
    /// Named collection of typed columns (7d).
    Table,
    /// Named record of typed fields (7d).
    Structure,
}

impl PropertyType {
    pub fn as_xisf_str(&self) -> &'static str {
        match self {
            Self::Boolean => "Boolean",
            Self::Int8 => "Int8",
            Self::Int16 => "Int16",
            Self::Int32 => "Int32",
            Self::Int64 => "Int64",
            Self::UInt8 => "UInt8",
            Self::UInt16 => "UInt16",
            Self::UInt32 => "UInt32",
            Self::UInt64 => "UInt64",
            Self::Float32 => "Float32",
            Self::Float64 => "Float64",
            Self::Complex32 => "Complex32",
            Self::Complex64 => "Complex64",
            Self::String => "String",
            Self::TimePoint => "TimePoint",
            Self::I8Vector => "I8Vector",
            Self::I16Vector => "I16Vector",
            Self::I32Vector => "I32Vector",
            Self::I64Vector => "I64Vector",
            Self::UI8Vector => "UI8Vector",
            Self::UI16Vector => "UI16Vector",
            Self::UI32Vector => "UI32Vector",
            Self::UI64Vector => "UI64Vector",
            Self::F32Vector => "F32Vector",
            Self::F64Vector => "F64Vector",
            Self::C32Vector => "C32Vector",
            Self::C64Vector => "C64Vector",
            Self::I8Matrix => "I8Matrix",
            Self::I16Matrix => "I16Matrix",
            Self::I32Matrix => "I32Matrix",
            Self::I64Matrix => "I64Matrix",
            Self::UI8Matrix => "UI8Matrix",
            Self::UI16Matrix => "UI16Matrix",
            Self::UI32Matrix => "UI32Matrix",
            Self::UI64Matrix => "UI64Matrix",
            Self::F32Matrix => "F32Matrix",
            Self::F64Matrix => "F64Matrix",
            Self::C32Matrix => "C32Matrix",
            Self::C64Matrix => "C64Matrix",
            Self::Table => "Table",
            Self::Structure => "Structure",
        }
    }

    pub fn from_xisf_str(s: &str) -> Result<Self> {
        match s {
            "Boolean" => Ok(Self::Boolean),
            "Int8" => Ok(Self::Int8),
            "Int16" => Ok(Self::Int16),
            "Int32" => Ok(Self::Int32),
            "Int64" => Ok(Self::Int64),
            "UInt8" => Ok(Self::UInt8),
            "UInt16" => Ok(Self::UInt16),
            "UInt32" => Ok(Self::UInt32),
            "UInt64" => Ok(Self::UInt64),
            "Float32" => Ok(Self::Float32),
            "Float64" => Ok(Self::Float64),
            "Complex32" => Ok(Self::Complex32),
            "Complex64" => Ok(Self::Complex64),
            "String" => Ok(Self::String),
            "TimePoint" => Ok(Self::TimePoint),
            "I8Vector" => Ok(Self::I8Vector),
            "I16Vector" => Ok(Self::I16Vector),
            "I32Vector" => Ok(Self::I32Vector),
            "I64Vector" => Ok(Self::I64Vector),
            "UI8Vector" => Ok(Self::UI8Vector),
            "UI16Vector" => Ok(Self::UI16Vector),
            "UI32Vector" => Ok(Self::UI32Vector),
            "UI64Vector" => Ok(Self::UI64Vector),
            "F32Vector" => Ok(Self::F32Vector),
            "F64Vector" => Ok(Self::F64Vector),
            "C32Vector" => Ok(Self::C32Vector),
            "C64Vector" => Ok(Self::C64Vector),
            "I8Matrix" => Ok(Self::I8Matrix),
            "I16Matrix" => Ok(Self::I16Matrix),
            "I32Matrix" => Ok(Self::I32Matrix),
            "I64Matrix" => Ok(Self::I64Matrix),
            "UI8Matrix" => Ok(Self::UI8Matrix),
            "UI16Matrix" => Ok(Self::UI16Matrix),
            "UI32Matrix" => Ok(Self::UI32Matrix),
            "UI64Matrix" => Ok(Self::UI64Matrix),
            "F32Matrix" => Ok(Self::F32Matrix),
            "F64Matrix" => Ok(Self::F64Matrix),
            "C32Matrix" => Ok(Self::C32Matrix),
            "C64Matrix" => Ok(Self::C64Matrix),
            "Table" => Ok(Self::Table),
            "Structure" => Ok(Self::Structure),
            other => Err(XisfError::InvalidProperty(format!("unknown type: {other}"))),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PropertyValue {
    Boolean(bool),
    Int8(i8),
    Int16(i16),
    Int32(i32),
    Int64(i64),
    UInt8(u8),
    UInt16(u16),
    UInt32(u32),
    UInt64(u64),
    Float32(f32),
    Float64(f64),
    /// Complex single-precision: (real, imag).
    Complex32(f32, f32),
    /// Complex double-precision: (real, imag).
    Complex64(f64, f64),
    String(std::string::String),
    TimePoint(std::string::String),
    I8Vector(Vec<i8>),
    I16Vector(Vec<i16>),
    I32Vector(Vec<i32>),
    I64Vector(Vec<i64>),
    UI8Vector(Vec<u8>),
    UI16Vector(Vec<u16>),
    UI32Vector(Vec<u32>),
    UI64Vector(Vec<u64>),
    F32Vector(Vec<f32>),
    F64Vector(Vec<f64>),
    /// Complex single-precision vector: each element is (real, imag).
    C32Vector(Vec<(f32, f32)>),
    /// Complex double-precision vector: each element is (real, imag).
    C64Vector(Vec<(f64, f64)>),
    I8Matrix(Vec<i8>, u32, u32),
    I16Matrix(Vec<i16>, u32, u32),
    I32Matrix(Vec<i32>, u32, u32),
    I64Matrix(Vec<i64>, u32, u32),
    UI8Matrix(Vec<u8>, u32, u32),
    UI16Matrix(Vec<u16>, u32, u32),
    UI32Matrix(Vec<u32>, u32, u32),
    UI64Matrix(Vec<u64>, u32, u32),
    F32Matrix(Vec<f32>, u32, u32),
    F64Matrix(Vec<f64>, u32, u32),
    /// Complex single-precision matrix (rows × cols).
    C32Matrix(Vec<(f32, f32)>, u32, u32),
    /// Complex double-precision matrix (rows × cols).
    C64Matrix(Vec<(f64, f64)>, u32, u32),
    /// Table: rows of column values, decoded from a binary data block (7d).
    Table(Vec<Vec<PropertyValue>>),
    /// Structure: named record of typed fields, decoded from a data block (7d).
    Structure(Vec<Property>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Property {
    pub id: String,
    pub type_: PropertyType,
    pub value: PropertyValue,
    pub comment: Option<String>,
    pub format: Option<String>,
}

impl Property {
    /// Find a property by ID in a slice.
    pub fn find<'a>(props: &'a [Property], id: &str) -> Option<&'a Property> {
        props.iter().find(|p| p.id == id)
    }

    /// Return the String value if this property holds one.
    pub fn as_str(&self) -> Option<&str> {
        match &self.value {
            PropertyValue::String(s) => Some(s.as_str()),
            PropertyValue::TimePoint(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Return the value as f64, widening from any numeric scalar type.
    pub fn as_f64(&self) -> Option<f64> {
        match self.value {
            PropertyValue::Float32(v) => Some(v as f64),
            PropertyValue::Float64(v) => Some(v),
            PropertyValue::Int8(v) => Some(v as f64),
            PropertyValue::Int16(v) => Some(v as f64),
            PropertyValue::Int32(v) => Some(v as f64),
            PropertyValue::Int64(v) => Some(v as f64),
            PropertyValue::UInt8(v) => Some(v as f64),
            PropertyValue::UInt16(v) => Some(v as f64),
            PropertyValue::UInt32(v) => Some(v as f64),
            PropertyValue::UInt64(v) => Some(v as f64),
            _ => None,
        }
    }
}
