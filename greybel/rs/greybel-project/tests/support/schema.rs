use typedef_core::RecordKey;

/// The texts of the members of enumeration `T`, in member order.
pub fn member_texts<T: TryFrom<u32> + RecordKey>() -> Vec<String> {
    (0..)
        .map_while(|value| T::try_from(value).ok())
        .map(|member| member.as_key().to_owned())
        .collect()
}
